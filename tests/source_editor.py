"""Check the dedicated editor origin, validation, history and concurrent file changes."""

import json
import signal
import subprocess
import tempfile
from pathlib import Path
import requests
from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "site"
    subprocess.run([exe, "new", path], check=True, capture_output=True, timeout=30)
    proc = subprocess.Popen(
        [exe, "dev", "--editor", "--port", "0"],
        cwd=path,
        env={"HOME": tmp},
        stderr=subprocess.PIPE,
        stdout=subprocess.DEVNULL,
        text=True,
    )
    try:
        private = proc.stderr.readline().strip()
        assert private.startswith("Private editor ")
        url, token = private.split()[-1].split("#")
        headers = {"X-Terra-Editor": token, "Origin": url.rstrip("/")}

        def post(op, **args):
            return requests.post(
                url + "source", headers=headers, json={"op": op, **args}, timeout=5
            )

        assert requests.post(url + "source", json={}, timeout=5).status_code == 403
        assert post("read", path="../.env").status_code == 422
        name = "pages/index.md"
        page = path / name
        assert name in post("list").json()
        original = post("read", path=name).json()
        assert (
            post("save", path=name, hash=original["hash"], text="invalid").status_code
            == 422
        )
        assert post(
            "save", path=name, hash=original["hash"], text=original["text"] + "\nWeb"
        ).ok
        assert page.read_text().endswith("Web")
        previous = next((path / ".terra/history").glob("*.json"))
        assert json.loads(previous.read_text())["text"] == original["text"]
        before = post("read", path=name).json()
        page.write_text(before["text"] + "\nAgent")
        assert (
            post(
                "save", path=name, hash=before["hash"], text=original["text"]
            ).status_code
            == 409
        )
        assert page.read_text().endswith("Agent")
    finally:
        if proc.poll() is None:
            proc.send_signal(signal.SIGINT)
        try:
            proc.wait(timeout=10)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
print("Private editor: file allowlist, concurrent edits, validation and history OK")
