"""Replay the recorded reference comparison on Terra only on a disposable, loopback-only installation."""

import json
import os
import shutil
import socket
import subprocess
import tempfile
import time
from pathlib import Path

import requests

ROOT = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    shutil.copy(ROOT / "demo.json", folder / "demo.json")
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    base = f"http://127.0.0.1:{port}"
    env = {k: v for k, v in os.environ.items() if not k.startswith(("TERRA_", "APP_"))}
    proc = subprocess.Popen(
        [ROOT / "target/debug/terra-cms", "serve", "--port", str(port)],
        cwd=folder,
        env=env,
    )
    try:
        session = requests.Session()

        def get(path):
            headers = (
                {"Host": "walks.example"}
                if path in ("/robots.txt", "/sitemap.xml")
                else {}
            )
            result = session.get(base + path, timeout=5, headers=headers)
            result.raise_for_status()
            return result.text

        for _ in range(120):
            try:
                get("/")
                break
            except requests.ConnectionError:
                assert proc.poll() is None
                time.sleep(0.1)
        else:
            raise TimeoutError("replay startup")
        api = base + "/admin/v1"
        session.headers.update(
            {"X-CSRF-TOKEN": session.get(api + "/session").json()["csrf"]}
        )
        key = (folder / "storage/admin.key").read_text().strip()
        assert session.post(api + "/login", json={"password": key}).ok
        session.headers.update(
            {"X-CSRF-TOKEN": session.get(api + "/session").json()["csrf"]}
        )
        url = base + "/admin/site"
        version = session.get(url).json()["version"]
        titles = [
            "Home",
            "Section",
            "Article",
            "Mirror",
            "Go",
            "Hidden",
            "Static",
            "Plain",
        ]
        items = [
            {
                "id": i,
                "pagetitle": title,
                "alias": title.lower(),
                "parent": 0 if i == 1 else 2 if i == 3 else 1,
                "published": int(i != 6),
                "template": 0 if i == 8 else 1,
            }
            for i, title in enumerate(titles, 1)
        ]
        items[2]["content"] = "BODY_MARKER"
        items[3].update(class_key="modSymLink", content="3")
        items[4].update(class_key="modWebLink", content="3")
        items[6].update(class_key="modStaticResource", content="assets/sample.txt")
        items[7].update(content_type=3, content="TEXT_MARKER")
        banner = {"contentid": 2, "tmplvarid": 1, "value": "Branch"}
        tables = {
            "site_content": items,
            "content_type": [{"id": 3, "mime_type": "text/plain"}],
            "site_templates": [
                {
                    "id": 1,
                    "templatename": "Review",
                    "content": "[[$Label]] | [[*content]] | Banner:[[*banner]]",
                }
            ],
            "site_htmlsnippets": [
                {"id": 1, "name": "Label", "snippet": "Title:[[*pagetitle]]"}
            ],
            "site_tmplvars": [{"id": 1, "name": "banner", "default_text": "@INHERIT"}],
            "site_tmplvar_templates": [{"tmplvarid": 1, "templateid": 1}],
            "site_tmplvar_contentvalues": [banner],
        }
        asset = folder / "storage/public/assets/sample.txt"
        asset.parent.mkdir(parents=True, exist_ok=True)

        def observe():
            result = {}
            for path in (
                "/section",
                "/section/article",
                "/mirror",
                "/go",
                "/hidden",
                "/static",
                "/plain.txt",
            ):
                response = session.get(base + path, allow_redirects=False, timeout=5)
                result[path] = (
                    response.status_code,
                    response.headers.get("Location"),
                    response.headers.get("Content-Type"),
                    response.text if response.ok else None,
                )
            return result

        observations = []
        for stage in range(3):
            if stage == 1:
                items[2]["content"] = "EDITED_MARKER"
                banner["value"] = "Changed"
            if stage == 2:
                items[2]["published"] = 0
            asset.write_text("NEW_FILE_MARKER" if stage else "FILE_MARKER")
            source = folder / "tables.json"
            dest = folder / f"snapshot-{stage}.json"
            source.write_text(json.dumps(tables))
            subprocess.run(
                [
                    "python3",
                    ROOT / "tests/reference/scripts/import_tables.py",
                    "--export",
                    source,
                    "--home",
                    "1",
                    "--out",
                    dest,
                ],
                check=True,
            )
            data = json.loads(dest.read_text())
            pages = {p["id"]: p for p in data["pages"]}
            pages[4]["mirror_local"] = True
            pages[5]["redirect_status"] = 301
            data["version"] = version
            saved = session.post(url, json=data, timeout=10)
            assert saved.ok, saved.text[:200]
            version = saved.json()
            observations.append(observe())
            assert "Banner:" + banner["value"] in get("/section")
            assert asset.read_text() in get("/static")
            assert session.get(base + "/hidden").status_code == 404
            plain = session.get(base + "/plain.txt")
            assert plain.text == "TEXT_MARKER" and plain.headers[
                "Content-Type"
            ].startswith("text/plain")
            redirect = session.get(base + "/go", allow_redirects=False)
            if stage < 2:
                article = get("/section/article")
                mirror = get("/mirror")
                assert (
                    items[2]["content"] in article
                    and "Banner:" + banner["value"] in article
                )
                assert (
                    "Title:Mirror" in mirror
                    and items[2]["content"] in mirror
                    and mirror.strip().endswith("Banner:")
                )
                assert (
                    redirect.status_code == 301
                    and redirect.headers["Location"] == "/section/article"
                )
            else:
                assert (
                    redirect.status_code == 404 and "Location" not in redirect.headers
                )
                for path in ["/section/article", "/mirror"]:
                    assert session.get(base + path).status_code == 404
        # Reapply only the initial import, then reproduce both edits through
        # normal editorial endpoints. Compare HTTP observations, not SQL rows.
        initial = json.loads((folder / "snapshot-0.json").read_text())
        imported = {p["id"]: p for p in initial["pages"]}
        imported[4]["mirror_local"] = True
        imported[5]["redirect_status"] = 301
        initial["version"] = version
        session.post(url, json=initial, timeout=10).raise_for_status()
        asset.write_text("FILE_MARKER")
        assert observe() == observations[0]
        branch = session.get(api + "/pages/2", timeout=5).json()
        stale = session.get(api + "/pages/3", timeout=5).json()
        branch["page"]["fields"]["banner"] = "Changed"
        session.post(
            api + "/pages", json=branch | {"action": "save"}, timeout=10
        ).raise_for_status()
        assert (
            session.post(
                api + "/pages", json=stale | {"action": "save"}, timeout=10
            ).status_code
            == 409
        )
        article = session.get(api + "/pages/3", timeout=5).json()
        article["page"]["content"] = "EDITED_MARKER"
        session.post(
            api + "/pages", json=article | {"action": "save"}, timeout=10
        ).raise_for_status()
        asset.write_text("NEW_FILE_MARKER")
        assert observe() == observations[1]
        article = session.get(api + "/pages/3", timeout=5).json()
        article["page"]["published"] = False
        session.post(
            api + "/pages", json=article | {"action": "save"}, timeout=10
        ).raise_for_status()
        assert observe() == observations[2]
        print("Terra comparison replay and independent edits OK")
    finally:
        proc.terminate()
        proc.wait(timeout=25)
