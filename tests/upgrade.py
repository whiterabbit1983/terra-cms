"""Offline release rehearsal. Both binaries must be independently trusted."""

import argparse
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

import requests
from grid_scale import ROOT, login
from replica import serve

parser = argparse.ArgumentParser()
parser.add_argument("--previous", required=True, type=Path)
parser.add_argument("--candidate", default=ROOT / "target/release/terra-cms", type=Path)
args = parser.parse_args()
old, new = args.previous.resolve(strict=True), args.candidate.resolve(strict=True)
assert old != new
backup = ROOT / "scripts/backup.py"
safe = {
    k: v
    for k, v in os.environ.items()
    if not k.startswith(("TERRA_", "APP_", "SESSION_"))
}


def run(folder, *cmd):
    subprocess.run(cmd, check=True, cwd=folder, env=safe, timeout=60)


def write_page(folder, url, text):
    password = (folder / "storage/admin.key").read_text().strip()
    client = login(url, password)
    endpoint = url + "/admin/v1/pages"
    item = client.get(endpoint + "/2", timeout=10).json()
    item["page"]["content"] = text
    client.post(
        endpoint, json={"action": "save", **item}, timeout=10
    ).raise_for_status()
    assert text in requests.get(url + "/about", timeout=10).text


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    live, recovery, bundle = [root / n for n in ("site", "rollback", "bundle")]
    live.mkdir()
    for f in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / f, live)
    run(live, "sh", "setup.sh")
    with serve(live, binary=old) as base:
        write_page(live, base, "PREVIOUS_REVISION")
        original = requests.get(base + "/about", timeout=10).content
    run(live, "python3", backup, "create", bundle)
    run(live, "python3", backup, "rehearse", bundle, "--scratch", root)
    for step in ("plan", "apply", "check"):
        run(live, new, "schema", step)
    with serve(live, binary=new, extra={"TERRA_SCHEMA_MODE": "check"}) as base:
        assert requests.get(base + "/about", timeout=10).content == original
        write_page(live, base, "AFTER_UPGRADE")
    with serve(live, binary=new, extra={"TERRA_SCHEMA_MODE": "check"}) as base:
        assert "AFTER_UPGRADE" in requests.get(base + "/about", timeout=10).text
    run(live, "python3", backup, "restore", bundle, recovery)
    for f in (".env", "storage/admin.key", "storage/site.json"):
        shutil.copy(live / f, recovery / f)
    with serve(recovery, binary=old) as base:
        assert requests.get(base + "/about", timeout=10).content == original
        write_page(recovery, base, "RESTORED_WRITE")
print("Previous version, offline backup, migration, restart and restored writer OK")
