"""Check a site handover and ensure an existing installation is never replaced."""

import json
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT, serve

binary = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)

    def cli(*args, fail=False):
        result = subprocess.run(
            [binary, *args, "--json"],
            cwd=root,
            env={"HOME": tmp, "PATH": tmp},
            check=False,
            text=True,
            capture_output=True,
            timeout=40,
        )
        assert bool(result.returncode) == fail, (
            args[0],
            result.stdout[:200],
            result.stderr[:200],
        )
        if not fail:
            return json.loads(result.stdout)["data"]

    for name in cli("starter", "list"):
        cli("new", name, "--starter", name)
        assert cli("validate", "--directory", name)["valid"]
        if name in ("shop", "portal", "members"):
            assert cli("status", "--directory", name)["changes"] == []
            cli("deploy", "bundle", "lossy.json", "--directory", name, fail=True)
            assert not (root / "lossy.json").exists()
            policy = "inventory.json" if name == "shop" else "runtime.json"
            with (root / name / policy).open("a") as f:
                f.write("\n")
            assert cli("status", "--directory", name)["changes"] == [
                {"path": policy, "change": "modified"}
            ]
    cli("starter", "component", "Hero", "--directory", "blank")
    page = root / "business/pages/index.md"
    page.write_text(page.read_text() + "\n\nReady to ship")
    sha = cli("deploy", "bundle", "seed.json", "--directory", "business")["sha256"]
    cli("deploy", "verify", "seed.json", "0" * 64, fail=True)
    cli("deploy", "verify", "seed.json", sha)
    for folder in ("stage", "production"):
        args = ["deploy", "install", "seed.json", sha, folder, "--confirm"]
        cli(*args)
        cli(*args, fail=True)
        with serve(root / folder, binary=binary) as url:
            assert "Ready to ship" in requests.get(url, timeout=5).text
            assert requests.get(url + "/services", timeout=5).status_code == 200
            assert requests.get(url + "/admin", timeout=5).status_code == 200
    assert (root / "stage/storage/admin.key").read_bytes() != (
        root / "production/storage/admin.key"
    ).read_bytes()
    print("Twelve starters, verified site seed, independent keys and manager OK")
