"""Check the dedicated editor origin, validation, history and concurrent file changes."""

import json
import signal
import subprocess
import sys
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
        assert post("form", name="../bad").status_code == 422
        assert post("locale", lang="../ru").status_code == 422
        assert post("locale", lang="en--gb").status_code == 422
        assert post("locale", lang="ru").json()["path"] == "locales/ru.json"
        (path / "locales/ru.json").write_text(
            json.dumps({"shop.title": "Магазин", "shop.price": "Цена"})
        )
        new_form = post("form", name="survey").json()["path"]
        assert new_form == "webforms/survey.json"
        initial = post("read", path=new_form).json()
        assert not json.loads(initial["text"])["enabled"]
        assert post("form", name="survey").status_code == 409
        invalid = json.loads(initial["text"])
        invalid["fields"] *= 2
        assert (
            post(
                "save", path=new_form, hash=initial["hash"], text=json.dumps(invalid)
            ).status_code
            == 422
        )
        assert post("read", path=new_form).json() == initial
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
        rows = post("history", path=name).json()
        assert rows[0]["hash"] == original["hash"]
        assert (
            post("history", path=name, revision=rows[0]["hash"]).json()["text"]
            == original["text"]
        )
        assert post("component", name="../bad").status_code == 422
        assert post("component", name="ApiCard").ok
        assert post("component", name="ApiCard").status_code == 409
        assert (
            (path / "components/ApiCard/template.html")
            .read_text()
            .startswith("<section")
        )
        assert post("draft", slug="../bad", title="Blocked").status_code == 422
        assert post("draft", slug="post", title="Draft", parent=9999).status_code == 422
        draft = post("draft", slug="post", title="Draft", parent=1)
        assert draft.ok, draft.text
        assert post("draft", slug="post", title="Duplicate").status_code == 409
        doc = draft.json()
        edit = post("read", path=doc["path"]).json()
        page_data = edit["page"]
        preview = post(
            "preview",
            path=doc["path"],
            hash=edit["hash"],
            page={
                **page_data,
                "content": "## Before saving\n\n<script>alert(1)</script>",
            },
        )
        assert (
            preview.ok
            and "Before saving" in preview.json()["html"]
            and "<script" not in preview.json()["html"]
        )
        assert "Before saving" not in (path / doc["path"]).read_text()
        assert page_data["id"] == doc["id"]
        assert post(
            "save",
            path=doc["path"],
            hash=edit["hash"],
            page=dict(page_data, content="Revision", title="New title"),
        ).ok
        source = (path / doc["path"]).read_text()
        assert source.endswith("Revision") and '"published": false' in source
        (path / "accounts.json").write_text('{"registration":"invite"}')
        policy = post("read", path="accounts.json").json()
        assert (
            post(
                "save", path="accounts.json", hash=policy["hash"], text="{}"
            ).status_code
            == 422
        )
        if "--browser" in sys.argv:
            subprocess.run(
                ["node", ROOT / "tests/source_editor.mjs", path],
                input=url + "#" + token,
                text=True,
                check=True,
                timeout=35,
            )
            assert (path / "pages/browser.md").is_file()
            before_models = (path / "runtime.json").read_bytes()
            assert post("models").json()["path"] == "runtime.json"
            assert (path / "runtime.json").read_bytes() == before_models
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
