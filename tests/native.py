"""Native executable must work by itself with no Python, shell or tools in PATH."""

import base64
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from replica import ROOT, serve


def run(*args, fail=False):
    p = subprocess.run(
        [binary, *args],
        cwd=home,
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert bool(p.returncode) == fail, (args[0], p.stderr, p.stdout[:150])
    return p.stdout


def command(*args, fail=False):
    return json.loads(run(*args, "--confirm", "--json", fail=fail))


with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp)
    env = {"PATH": str(home / "empty"), "HOME": tmp, "LANG": "C.UTF-8"}
    binary = home / "terra"
    shutil.copy2(ROOT / "target/debug/terra-cms", binary)
    run("init")
    for mode in ("plan", "apply", "check"):
        run("schema", mode)
    with serve(home, binary=binary) as url:
        env.update(
            TERRA_URL=url, TERRA_TOKEN=(home / "storage/admin.key").read_text().strip()
        )
        assert command("whoami")["data"]["name"] == "root"
        command("pull", "--directory", "checkout")
        command("agent", "init", "--directory", "checkout")
    del env["TERRA_TOKEN"]
    checksum = hashlib.sha256(binary.read_bytes()).hexdigest()
    command("install", "bin", "--sha256", checksum)
    command("install", "bin", "--sha256", checksum, fail=True)
    (home / "scheduled").mkdir(mode=0o700)
    for _ in range(2):
        command("backup", "scheduled", "scheduled")
    assert len(list((home / "scheduled").iterdir())) == 1
    assert command("archive", "sqlite", "storage/terra.sqlite")["data"]["deleted"] == 0
    command("backup", "create", "backup")
    (home / "slots").mkdir(mode=0o700)
    command("upgrade", "stage", "slots", str(binary), "one", checksum)
    command("upgrade", "activate", "slots", "one", checksum, "backup", "none", "true")
    assert command("upgrade", "status", "slots")["data"]["active"] == "one"
    (home / "reviewed.json").write_text("{}")

    key = base64.b64encode(
        bytes.fromhex("302e020100300506032b657004220420") + os.urandom(32)
    ).decode()
    (home / "key.pem").write_text(
        f"-----BEGIN PRIVATE KEY-----\n{key}\n-----END PRIVATE KEY-----\n"
    )
    signed = command("catalog", "sign", "key.pem", "index.json", '["reviewed.json"]')
    assert len(base64.b64decode(signed["data"]["public_key"])) == 32
    assert (
        len(
            base64.b64decode(json.loads((home / "index.json").read_text())["signature"])
        )
        == 64
    )
    command("backup", "verify", "backup")
    assert command("backup", "rehearse", "backup", ".")["data"]["commits"] >= 1
    command("backup", "restore", "backup", "restored")
    command("backup", "restore", "backup", "restored", fail=True)
    (home / "backup/data/extra").write_text("tamper")
    command("backup", "verify", "backup", fail=True)
    print("Native CLI, standalone writer, project and offline backup without PATH OK")
