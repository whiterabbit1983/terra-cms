"""Exercise builds in separate working directories with no installed development tools."""

import json
import subprocess
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import requests
from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    procs = []

    def cli(*args):
        p = subprocess.run(
            [exe, *args, "--json"],
            env={"PATH": ""},
            cwd=root,
            capture_output=True,
            timeout=60,
            check=False,
            text=True,
        )
        assert not p.returncode, (args, p.stdout, p.stderr)
        return json.loads(p.stdout)["data"]

    try:
        hosts = {}
        previous_key = None
        for i, name in enumerate(["business", "catalog", "blog", "portfolio"]):
            cli("new", name, "--starter", name)
            verify = cli("release", "keygen", "--key", name + ".key")["verify_key"]
            folder = root / (name + "-service")
            folder.mkdir(mode=0o700)
            exe_path = folder / "app"
            report = cli(
                "build",
                "--site",
                name,
                "--directory",
                name,
                "--key",
                name + ".key",
                "--sequence",
                "1",
                "--output",
                exe_path,
            )
            assert "/" in report["routes"]
            process = subprocess.Popen(
                [exe_path],
                cwd=folder,
                env={
                    "TERRA_SITE_ID": name,
                    "TERRA_VERIFY_KEY": verify,
                    "TERRA_PORT": "0",
                },
                stderr=subprocess.PIPE,
                text=True,
            )
            procs.append(process)
            address = process.stderr.readline().strip().split()[-1]
            assert address.startswith("http://127.0.0.1:")
            hosts[address] = report["sha256"]
            assert list(folder.iterdir()) == [exe_path]
            if i:
                wrong = subprocess.run(
                    [exe_path],
                    env={
                        "TERRA_SITE_ID": name,
                        "TERRA_VERIFY_KEY": previous_key,
                        "TERRA_PORT": "0",
                    },
                    capture_output=True,
                    timeout=10,
                    check=False,
                )
                assert wrong.returncode and b"Untrusted release" in wrong.stderr
            previous_key = verify

        def probe(url):
            response = requests.get(url + "/healthz", timeout=10)
            assert response.headers["x-terra-release"] == hosts[url]
            assert requests.get(url + "/", timeout=10).ok

        start = time.monotonic()
        with ThreadPoolExecutor(max_workers=8) as clients:
            list(clients.map(probe, list(hosts) * 50))
        print(
            f"Four sites, separate trust roots, 400 HTTP requests in {time.monotonic() - start:.2f}s"
        )
    finally:
        for proc in procs:
            proc.terminate()
            proc.wait(timeout=10)
