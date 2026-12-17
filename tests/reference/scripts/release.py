"""Offline release slots. Trust the independently supplied SHA-256, never the filename."""

import argparse
import fcntl
import hashlib
import json
import os
import re
import shutil
import tempfile
from pathlib import Path

from backup import require, verify


def check(path, expected):
    require(path.is_file() and not path.is_symlink(), "Invalid binary")
    with path.open("rb") as stream:
        actual = hashlib.file_digest(stream, "sha256").hexdigest()
    require(actual == expected, "Binary digest mismatch")


def slot(label):
    require(
        re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]{0,63}", label), "Invalid release label"
    )
    return "terra-" + label


def current(link):
    if not link.is_symlink():
        require(not link.exists(), "Refusing to overwrite an unmanaged file")
        return "none"
    target = os.readlink(link)
    require(target == slot(target.removeprefix("terra-")), "Unmanaged symlink")
    return target[6:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("status")
    stage = commands.add_parser("stage")
    stage.add_argument("binary", type=Path)
    switch = commands.add_parser("activate")
    switch.add_argument("--expect", required=True)
    switch.add_argument("--backup", required=True, type=Path)
    switch.add_argument("--stopped", action="store_true", required=True)
    for command in (stage, switch):
        command.add_argument("label")
        command.add_argument("--sha256", required=True)
    args = parser.parse_args()
    root = args.directory
    require(
        root.is_dir() and not root.is_symlink() and not root.stat().st_mode & 0o022,
        "Use a dedicated directory without group/world write access",
    )
    link = root / "current"
    with (root / ".release.lock").open("ab") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        active = current(link)
        if args.action == "status":
            print(
                json.dumps(
                    {
                        "active": active,
                        "slots": sorted(
                            p.name[6:] for p in root.glob("terra-*") if p.is_file()
                        ),
                    }
                )
            )
            return
        require(args.label != "none", "Reserved label")
        dest = root / slot(args.label)
        with tempfile.TemporaryDirectory(dir=root) as tmp:
            candidate = Path(tmp) / "candidate"
            if args.action == "stage":
                require(
                    args.binary.is_file() and not args.binary.is_symlink(),
                    "Expected a regular binary",
                )
                shutil.copyfile(args.binary, candidate)
                check(candidate, args.sha256)
                candidate.chmod(0o555)
                os.link(candidate, dest)
            else:
                require(active == args.expect, "Active release changed")
                verify(args.backup)
                check(dest, args.sha256)
                require(os.access(dest, os.X_OK), "Not executable")
                candidate.symlink_to(dest.name)
                candidate.replace(link)
        print(json.dumps({"active": current(link), "sha256": args.sha256}))


if __name__ == "__main__":
    main()
