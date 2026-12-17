"""Verify disposable preview, rejection of bad edits and browser reload endpoint."""

import os
import signal
import shutil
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
    shutil.rmtree(project / ".terra")
    (project / "assets").mkdir()
    (project / "assets/main.css").write_text("body{color:navy}")
    hero = project / "components/Banner"
    hero.mkdir(parents=True)
    (hero / "component.json").write_text('{"name":"Banner"}')
    (hero / "template.html").write_text("<aside>Banner</aside>")
    (hero / "style.css").write_text("aside{color:red}")
    (project / "pages/notes").mkdir()
    (project / "pages/notes/example.md").write_text(
        '---\n{"id":42,"parent":1,"title":"Draft","slug":"draft","template":"Base","fields":{},"published":false,"menu":false}\n---\nHidden'
    )
    run("validate", "--directory", "site")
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
        assert get("draft").status_code == 404
        assert "Hidden" in get("_terra/page/42").text
        assert "navy" in get("assets/main.css").text
        assert "red" in get("assets/components/Banner/style.css").text
        file = project / "pages/index.md"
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
