"""Trusted optional cargo build, followed by a completely toolchain-free server."""

import json
import secrets
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)

    def cli(*args, ok=True):
        result = subprocess.run(
            [exe, *args, "--json"],
            cwd=root,
            capture_output=True,
            timeout=1200,
            check=False,
            text=True,
        )
        assert (result.returncode == 0) == ok, (
            result.stderr[-1000:],
            result.stdout[-1800:],
        )
        if ok:
            return json.loads(result.stdout)["data"]

    pin = cli("release", "keygen", "--key", "key")["verify_key"]
    cli("new", "project", "--starter", "business")
    assets = root / "project/assets"
    assets.mkdir()
    content = secrets.token_bytes(128 * 1024)
    (assets / "binary.png").write_bytes(content)
    (assets / "empty.css").touch()
    opts = [
        "--directory",
        "project",
        "--site",
        "company",
        "--sequence",
        "1",
        "--key",
        "key",
        "--native",
    ]
    cli("build", *opts, "--output", "bad", ok=False)
    cli("build", *opts, "--output", "bad", "--runtime-source", "project", ok=False)
    for profile in ["strict", "operator"]:
        info = cli(
            "build",
            *opts,
            "--profile",
            profile,
            "--runtime-source",
            ROOT,
            "--output",
            profile,
        )
        assert info["native"]
        verify = [
            "release",
            "verify",
            "--site",
            "company",
            "--verify-key",
            pin,
            "--app",
        ]
        assert cli(*verify, profile) == info
        raw = (root / profile).read_bytes()
        assert raw.count(content) == 1
        damaged = bytearray(raw)
        damaged[raw.index(content)] ^= 1
        (root / "changed").write_bytes(damaged)
        cli(*verify, "changed", ok=False)
        proc = subprocess.Popen(
            [root / profile],
            cwd=root,
            env={
                "PATH": "",
                "TERRA_PORT": "0",
                "TERRA_VERIFY_KEY": pin,
                "TERRA_SITE_ID": "company",
                "TERRA_STATE_URL": f"sqlite://{root}/state.sqlite?mode=rwc",
                "TERRA_OFFICE_TOKEN": secrets.token_hex(32),
            },
            stderr=subprocess.PIPE,
            text=True,
        )
        try:
            line = proc.stderr.readline().strip()
            assert "http://" in line, line
            url = line.split()[-1]
            assert requests.get(url + "/", timeout=5).ok
            assert (
                requests.get(url + "/assets/binary.png", timeout=5).content == content
            )
            assert requests.get(url + "/assets/empty.css", timeout=5).content == b""
            assert requests.get(url + "/office", timeout=5).status_code == (
                200 if profile == "operator" else 404
            )
            assert requests.get(url + "/admin", timeout=5).status_code == 404
        finally:
            proc.terminate()
            proc.wait(timeout=10)
        print(profile, "native ELF, raw embedded assets and signature OK", flush=True)
