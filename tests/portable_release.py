"""Check a single bundled tool and two sealed apps without PATH or sibling runtimes."""

import http.client
import json
import os
import secrets
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[1]
windows = os.name == "nt"
suffix = ".exe" if windows else ""
profile = "debug" if "--debug" in sys.argv else "release"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    exe = root / ("terra" + suffix)
    shutil.copy2(ROOT / "target" / profile / ("terra-cms" + suffix), exe)
    clean = {
        key: os.environ[key]
        for key in ["SYSTEMROOT", "WINDIR", "TEMP", "TMP"]
        if key in os.environ
    }
    clean["PATH"] = ""

    def cli(*args, ok=True):
        result = subprocess.run(
            [exe, *args, "--json"],
            env=clean,
            cwd=root,
            check=False,
            text=True,
            capture_output=True,
            timeout=90,
        )
        assert (result.returncode == 0) == ok, (
            args,
            result.stdout[:500],
            result.stderr[:500],
        )
        if ok:
            return json.loads(result.stdout)["data"]

    pin = cli("release", "keygen", "--key", "key")["verify_key"]
    cli("new", "project", "--starter", "business")
    for mode in ["strict", "operator"]:
        directory = root / mode
        directory.mkdir()
        app = directory / ("app" + suffix)
        opts = [
            "build",
            "--directory",
            "project",
            "--key",
            "key",
            "--profile",
            mode,
            "--site",
            "company",
            "--sequence",
            "1",
            "--output",
        ]
        if windows:
            cli(*opts, directory / "app.txt", ok=False)
        report = cli(*opts, app)
        assert report["platform"] == ("windows-pe" if windows else "linux-elf")
        assert list(directory.iterdir()) == [app]
        verify = [
            "release",
            "verify",
            "--site",
            "company",
            "--verify-key",
            pin,
            "--app",
        ]
        assert cli(*verify, app) == report
        damaged = root / "damaged"
        raw = bytearray(app.read_bytes())
        raw[len(raw) // 2] ^= 1
        damaged.write_bytes(raw)
        cli(*verify, damaged, ok=False)
        runenv = dict(
            clean,
            TERRA_VERIFY_KEY=pin,
            TERRA_SITE_ID="company",
            TERRA_PROFILE=mode,
            TERRA_PORT="0",
            TERRA_STATE_URL=(directory / "state.sqlite")
            .as_uri()
            .replace("file:", "sqlite:", 1)
            + "?mode=rwc",
            TERRA_OFFICE_TOKEN=secrets.token_hex(32),
        )
        proc = subprocess.Popen(
            [app], env=runenv, cwd=directory, stderr=subprocess.PIPE, text=True
        )
        try:
            line = proc.stderr.readline().strip()
            assert "http://127.0.0.1:" in line, line
            addr = urlparse(line.split()[-1])
            for path, status in [
                ("/healthz", 204),
                ("/", 200),
                ("/admin", 404),
                ("/office", 200 if mode == "operator" else 404),
            ]:
                client = http.client.HTTPConnection(
                    addr.hostname, addr.port, timeout=10
                )
                try:
                    client.request("GET", path)
                    response = client.getresponse()
                    assert response.status == status, (path, response.status)
                    if path == "/healthz":
                        assert response.getheader("x-terra-release") == report["sha256"]
                    response.read()
                finally:
                    client.close()
        finally:
            proc.terminate()
            proc.wait(timeout=15)
        assert (directory / "state.sqlite").exists() == (mode == "operator")
        print(
            report["platform"],
            mode,
            "bundled build, tamper refusal and isolated startup OK",
        )
