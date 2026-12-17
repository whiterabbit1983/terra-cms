"""Rehearse a cold restore and compare public, Office and private operations over HTTP."""

import json
import subprocess
import time
from pathlib import Path

import requests


def schedule(exe, folder, url):
    import fcntl

    root = folder / "schedule"
    root.mkdir(mode=0o700)
    db = "postgres:commerce" if url.startswith("postgres:") else "shop.sqlite"

    def run(*extra, ok=True, confirm=True):
        flags = ["--confirm"] if confirm else []
        r = subprocess.run(
            [
                exe,
                "release",
                "scheduled",
                "--directory",
                root,
                "--site",
                "shop",
                "--database",
                db,
                "--json",
                *flags,
                *extra,
            ],
            env={"PATH": "", "TERRA_SNAPSHOT_URL": url},
            cwd=folder,
            timeout=30,
            text=True,
            capture_output=True,
            check=False,
        )
        assert (r.returncode == 0) == ok, (r.stdout[:300], r.stderr[:300])
        if ok:
            return json.loads(r.stdout)["data"]

    def age(report, stamp):
        file = Path(report["path"])
        prefix, _, digest = file.name.rsplit(".", 2)
        past = root / f"{prefix}.{stamp:020}.{digest}"
        file.rename(past)
        return past

    run(confirm=False, ok=False)
    run("--keep", "1", ok=False)
    root.chmod(0o755)
    run(ok=False)
    root.chmod(0o700)
    first = run()
    assert first["created"] and not run()["created"]
    old = age(first, 1)
    with (root / "unrelated").open("w") as other:
        other.write("keep")
    import os

    lock = os.open(root, os.O_RDONLY)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX)
        run(ok=False)
    finally:
        os.close(lock)
    recent = age(run(), 2)
    result = run("--keep", "2")
    assert result["removed"] == 1 and not old.exists() and recent.is_file()
    assert (root / "unrelated").read_text() == "keep"
    latest = Path(result["path"])
    latest.write_bytes(b"damaged")
    run(ok=False)
    latest.unlink()
    latest.symlink_to(recent)
    run(ok=False)
    assert recent.is_file()
    print(f"{db}: live snapshots, lock, interval, retention and tamper refusal OK")


def rehearse(
    exe, folder, runtime, env, trial_url, auth, alice, expected, private, gallery
):
    start = time.monotonic()
    pg = trial_url.startswith("postgres:")
    source = "postgres:commerce" if pg else "shop.sqlite"
    target = "postgres:drill" if pg else "drill.sqlite"

    def transfer(*args):
        process = subprocess.run(
            [
                exe,
                "release",
                *args,
                "--site",
                "shop",
                "--stopped",
                "--confirm",
                "--json",
            ],
            cwd=folder,
            env={
                "PATH": "",
                "TERRA_SNAPSHOT_URL": env["TERRA_STATE_URL"],
                "TERRA_RESTORE_URL": trial_url,
            },
            text=True,
            capture_output=True,
            timeout=60,
            check=False,
        )
        assert not process.returncode, process.stdout[:300]
        return json.loads(process.stdout)["data"]

    snapshot = transfer("snapshot", "--database", source, "--output", "drill.backup")
    copied = time.monotonic()
    transfer(
        "restore",
        "--database",
        "drill.backup",
        "--output",
        target,
        "--sha256",
        snapshot["sha256"],
    )
    restored = time.monotonic()
    proc = subprocess.Popen(
        [runtime],
        cwd=folder,
        stderr=subprocess.PIPE,
        text=True,
        env={**env, "TERRA_STATE_URL": trial_url},
    )
    try:
        line = proc.stderr.readline()
        assert "http://127.0.0.1:" in line, line
        addr = line.split()[-1]

        def get(path, headers=None):
            return requests.get(addr + path, headers=headers, timeout=5)

        assert get("/healthz").status_code == 204
        for role in ["alice", "bob"]:
            assert get("/api/member", auth[role]).status_code == 401
        login = requests.post(
            addr + "/api/member/login", json={"key": alice}, timeout=5
        )
        assert login.status_code == 204
        credentials = {
            **auth,
            "alice": {"Cookie": login.headers["set-cookie"].split(";")[0]},
        }
        for (path, role), value in expected.items():
            reply = get(path, credentials.get(role))
            assert reply.ok and reply.json() == value, (path, role)
        url, payload = private
        assert get(url, credentials["alice"]).content == payload
        assert get(url).status_code == 401
        ident, raw = gallery
        assert get("/api/gallery/" + ident).content == raw
        print(
            f"{target}: snapshot {copied - start:.2f}s, restore {restored - copied:.2f}s, restart and HTTP comparisons {time.monotonic() - restored:.2f}s"
        )
    finally:
        proc.terminate()
        proc.wait(timeout=10)
