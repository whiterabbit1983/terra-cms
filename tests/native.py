"""Native executable must work by itself with no Python, shell or tools in PATH."""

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
    command("backup", "create", "backup")
    command("backup", "verify", "backup")
    assert command("backup", "rehearse", "backup", ".")["data"]["commits"] >= 1
    command("backup", "restore", "backup", "restored")
    command("backup", "restore", "backup", "restored", fail=True)
    (home / "backup/data/extra").write_text("tamper")
    command("backup", "verify", "backup", fail=True)
    print("Native CLI, standalone writer, project and offline backup without PATH OK")
