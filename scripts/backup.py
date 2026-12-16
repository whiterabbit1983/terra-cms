"""Offline Terra backup, verification and isolated restore. See docs/operations.md."""
import argparse
import base64
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
from contextlib import closing, contextmanager
from pathlib import Path


def require(ok, message):
    if not ok:
        raise ValueError(message)


def files(root):
    require(not root.is_symlink() and root.is_dir(), f"Not a directory: {root}")
    for path in sorted(root.iterdir()):
        require(not path.is_symlink(), f"Symlink: {path}")
        if path.is_dir():
            yield from files(path)
        else:
            require(path.is_file(), f"Special file: {path}")
            yield path


def checksum(tree):
    result = {}
    for path in files(tree):
        with path.open("rb") as stream:
            result[str(path.relative_to(tree))] = hashlib.file_digest(stream, "sha256").hexdigest()
    return result


@contextmanager
def fresh(destination):
    destination = destination.absolute()
    require(not destination.exists() and not destination.is_symlink(), "Destination exists")
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        stage = Path(tmp) / "stage"
        stage.mkdir()
        yield stage
        destination.mkdir()
        try:
            stage.rename(destination)
        except Exception:
            destination.rmdir()
            raise


def check_db(conn):
    require(conn.execute("PRAGMA integrity_check").fetchall() == [("ok",)], "Database integrity failure")
    require(conn.execute("SELECT max(version) FROM site_commits").fetchone()[0] is not None,
            "No Terra commit")
    conn.execute("SELECT resource_id FROM resource_versions LIMIT 1")
    if conn.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='media_history'").fetchone():
        history = "SELECT checksum,bytes FROM media_history"
        if conn.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='media_blobs'").fetchone():
            history = ("SELECT h.checksum,CASE WHEN length(h.bytes)>0 THEN h.bytes ELSE b.bytes END "
                       "FROM media_history h LEFT JOIN media_blobs b ON b.checksum=h.checksum")
        for key, data in conn.execute(history):
            require(bool(data), "Missing media archive")
            require(base64.b64encode(hashlib.sha256(data).digest()).decode() == key,
                    "Media archive checksum mismatch")


def pg_env():
    # Use standard libpq variables, never pass connection strings on the command line.
    require(os.getenv("PGDATABASE"), "Set PGDATABASE to a dedicated Terra database")
    return os.environ.copy()


def create(args):
    roots = {"storage/public": Path("storage/public")}
    for label, variable, default in [
        ("storage/elements", "TERRA_ELEMENT_ROOT", "storage/elements"),
        ("sources/external", "TERRA_MEDIA_MOUNT", ""),
        ("catalog", "TERRA_PACKAGE_CATALOG", ""),
    ]:
        path = os.getenv(variable, default)
        if path and (variable in os.environ or Path(path).exists()):
            roots[label] = Path(path)
    config = json.loads(os.getenv("TERRA_FILE_SOURCES", "{}"))
    mirrors = dict(item.split("=", 1) for item in args.mirror)
    for name, source in config.items():
        require(name not in ("local", "external") and name.isascii() and name
                and all(c.isalnum() or c in "_-" for c in name), "Invalid source ID")
        if source.get("s3") is not None:
            require(name in mirrors, f"Supply --mirror {name}=PATH for remote source")
            roots["sources/" + name] = Path(mirrors.pop(name))
        else:
            roots["sources/" + name] = Path(source["path"])
    require(not mirrors, "Unknown remote source")
    for path in roots.values():
        require(not args.destination.resolve().is_relative_to(path.resolve()), "Output inside source")
        for _ in files(path):
            pass
    with fresh(args.destination) as stage:
        data = stage / "data"
        for label, path in roots.items():
            shutil.copytree(path, data / label, copy_function=shutil.copyfile, symlinks=True)
        if args.postgres:
            with (data / "database.dump").open("xb") as out:
                subprocess.run(["pg_dump", "-Fc", "--exclude-table-data=public.active_logins",
                                "--exclude-table-data=public.mail_codes"], env=pg_env(), stdout=out, check=True)
        else:
            require(not os.getenv("TERRA_DATABASE_URL", "sqlite:").startswith("postgres"),
                    "Use --postgres and libpq environment")
            if args.sqlite is None:
                require(os.environ.get("TERRA_DATABASE_URL", "sqlite://storage/terra.sqlite?mode=rwc")
                        == "sqlite://storage/terra.sqlite?mode=rwc", "Specify --sqlite PATH for custom databases")
            db = args.sqlite or Path("storage/terra.sqlite")
            require(db.is_file() and not db.is_symlink(), "Missing SQLite database")
            with closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True)) as src, \
                    closing(sqlite3.connect(data / "storage/terra.sqlite")) as dst:
                src.backup(dst)
                check_db(dst)
                with dst:
                    dst.execute("DELETE FROM active_logins")
                    dst.execute("DELETE FROM mail_codes")
                dst.execute("VACUUM")
        manifest = {"format": 1, "postgres": args.postgres, "files": checksum(data)}
        (stage / "manifest.json").write_text(json.dumps(manifest, indent=2))
        verify(stage)


def scheduled(args):
    """Run once from a timer. Do not follow links or remove previous bundles."""
    import fcntl
    import time

    root = args.destination
    require(root.is_dir() and not root.is_symlink() and not (root.stat().st_mode & 0o077),
            "Use a dedicated private backup directory (0700)")
    require(1 <= args.hours <= 8760, "Invalid backup interval")
    require(not root.resolve().is_relative_to(Path("storage").resolve()), "Use external storage")
    with Path("storage/.backup.lock").open("ab") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        bucket = int(time.time()) // (args.hours * 3600)
        args.destination = root / f"terra-{args.hours}h-{bucket:010d}"
        if args.destination.exists():
            verify(args.destination)
            print("Already verified:", args.destination.name)
            return
        create(args)
        print("Created:", args.destination.name)


def verify(bundle):
    require(not bundle.is_symlink() and not (bundle / "manifest.json").is_symlink(), "Invalid bundle")
    manifest = json.loads((bundle / "manifest.json").read_text())
    data = bundle / "data"
    require(manifest["format"] == 1 and checksum(data) == manifest["files"], "Checksum mismatch")
    if manifest["postgres"]:
        with (data / "database.dump").open("rb") as stream:
            subprocess.run(["pg_restore", "--file=/dev/null"], stdin=stream, check=True)
    else:
        db = data / "storage/terra.sqlite"
        with closing(sqlite3.connect(db.resolve().as_uri() + "?mode=ro&immutable=1", uri=True)) as conn:
            check_db(conn)
    return manifest


def restore(args):
    manifest = verify(args.bundle)
    require(not args.destination.resolve().is_relative_to(args.bundle.resolve()), "Output inside bundle")
    with fresh(args.destination) as stage:
        shutil.copytree(args.bundle / "data", stage, dirs_exist_ok=True, copy_function=shutil.copyfile)
        require(checksum(stage) == manifest["files"], "Restore checksum mismatch")
        if manifest["postgres"]:
            # Always create a new database. Never clean or reuse an existing one.
            name = pg_env()["PGDATABASE"]
            require(name.isascii() and name.isidentifier() and len(name) <= 63, "Invalid database name")
            subprocess.run(["createdb", "--template=template0", name], check=True)
            with (stage / "database.dump").open("rb") as stream:
                subprocess.run(["pg_restore", "--single-transaction", "--no-owner", "--no-privileges",
                                "--dbname", name], stdin=stream, check=True)
            (stage / "database.dump").unlink()


def inspect_revisions(conn):
    count = 0
    for version, raw, order in conn.execute(
            "SELECT version,metadata,page_order FROM site_commits ORDER BY version"):
        ids = json.loads(order)
        require(isinstance(json.loads(raw), dict) and isinstance(ids, list)
                and len(set(ids)) == len(ids) and 1 in ids, "Invalid commit metadata or order")
        remaining = set(ids)
        for key, data in conn.execute("""
                SELECT r.resource_id,r.data FROM resource_versions r
                JOIN (SELECT resource_id,MAX(version) v FROM resource_versions
                      WHERE version<=? GROUP BY resource_id) last
                ON last.resource_id=r.resource_id AND last.v=r.version WHERE r.data<>''""", (version,)):
            page = json.loads(data)
            if "body_hash" in page:
                digest = page["body_hash"]
                row = conn.execute("SELECT source FROM document_bodies WHERE hash=?", (digest,)).fetchone()
                require(row and not page["content"] and
                        base64.b64encode(hashlib.sha256(row[0].encode()).digest()).decode() == digest,
                        f"Invalid document body at version {version}")
            require(key in remaining and page["id"] == key,
                    f"Resource identity mismatch at version {version}")
            remaining.remove(key)
        require(not remaining, f"Missing resource at version {version}")
        count += 1
    require(count, "No retained commits")
    return count


def rehearse(args):
    require(not verify(args.bundle)["postgres"], "Use a separate PostgreSQL restore database")
    with tempfile.TemporaryDirectory(dir=args.scratch) as tmp:
        args.destination = Path(tmp) / "trial"
        restore(args)
        db = args.destination / "storage/terra.sqlite"
        before = db.stat().st_size
        with closing(sqlite3.connect(db)) as conn:
            for table in ("mail_codes", "active_logins"):
                require(not conn.execute(f"SELECT 1 FROM {table} LIMIT 1").fetchone(),
                        "Transient authentication data present")
            commits = inspect_revisions(conn)
            conn.execute("REINDEX")
            conn.execute("ANALYZE")
            conn.execute("VACUUM")
            check_db(conn)
            require(inspect_revisions(conn) == commits, "Commit count changed")
        print(json.dumps({"commits": commits, "original_bytes": before,
                          "maintained_bytes": db.stat().st_size}))


def main():
    os.umask(0o077)
    cli = argparse.ArgumentParser(description=__doc__)
    commands = cli.add_subparsers(required=True)
    new = commands.add_parser("create")
    new.add_argument("destination", type=Path)
    group = new.add_mutually_exclusive_group()
    group.add_argument("--sqlite", type=Path)
    group.add_argument("--postgres", action="store_true")
    new.add_argument("--mirror", action="append", default=[], metavar="SOURCE=DIR")
    new.set_defaults(run=create)
    timer = commands.add_parser("scheduled")
    timer.add_argument("destination", type=Path)
    timer.add_argument("--hours", type=int, default=24)
    source = timer.add_mutually_exclusive_group()
    source.add_argument("--sqlite", type=Path)
    source.add_argument("--postgres", action="store_true")
    timer.add_argument("--mirror", action="append", default=[], metavar="SOURCE=DIR")
    timer.set_defaults(run=scheduled)
    check = commands.add_parser("verify")
    check.add_argument("bundle", type=Path)
    check.set_defaults(run=lambda args: verify(args.bundle))
    load = commands.add_parser("restore")
    load.add_argument("bundle", type=Path)
    load.add_argument("destination", type=Path)
    load.set_defaults(run=restore)
    trial = commands.add_parser("rehearse")
    trial.add_argument("bundle", type=Path)
    trial.add_argument("--scratch", type=Path, required=True)
    trial.set_defaults(run=rehearse)
    args = cli.parse_args()
    args.run(args)
    print("Terra backup operation OK")


if __name__ == "__main__":
    main()
