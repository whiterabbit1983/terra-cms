"""Verify disposable preview, rejection of bad edits and browser reload endpoint."""

import os
import signal
import subprocess
import tempfile
import time
from pathlib import Path
import requests
from replica import ROOT

binary = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    env = {"PATH": tmp, "HOME": tmp, "LANG": "C.UTF-8"}
    project = Path(tmp) / "site"

    def run(*args):
        return subprocess.check_output([binary, *args], env=env, cwd=tmp, timeout=30)

    run("new", "site", "--title", "Start")
    proc = subprocess.Popen(
        [binary, "dev", "--port", "0", "--interval", "250"],
        cwd=project,
        env=env,
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        log = proc.stderr.readline()
        assert "Terra preview" in log, log
        url = log.split()[-1]

        def get(path=""):
            return requests.get(url + path, timeout=4)

        assert get().status_code == 200
        assert "/_terra/revision" in get().text
        assert (
            requests.get(url, headers={"Host": "wrong.test"}, timeout=5).status_code
            == 400
        )
        assert get("admin").status_code == 404
        file = project / "pages/1.md"
        text = file.read_text()
        file.write_text("invalid")
        time.sleep(0.7)
        assert "Start" in get().text
        before = get("_terra/revision").text
        file.write_text(text + "\n\nSecond draft")
        for _ in range(60):
            if "Second draft" in get().text:
                break
            time.sleep(0.1)
        assert "Second draft" in get().text and before != get("_terra/revision").text
    finally:
        if proc.poll() is None:
            proc.send_signal(signal.SIGINT)
        try:
            proc.wait(timeout=10)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
        if proc.returncode:
            print(proc.stderr.read()[-1500:])
    assert not (project / "storage").exists()
    print("Local preview, live reload, host guard and invalid edit rollback OK")
