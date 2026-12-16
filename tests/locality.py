"""An unavailable unrelated source must not enter a page-local operation."""

import json
import shutil
import sqlite3
import subprocess
import tempfile
from pathlib import Path

from grid_scale import ROOT, login
from replica import serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    site = json.loads((ROOT / "demo.json").read_text())
    site["forms"] = {"editor:Base": {"hidden": ["tv:story"]}}
    site["variables"] = {
        "story": {"kind": "blocks", "template": "", "fallback": "", "options": []}
    }
    for i in [1, 2]:
        site["pages"][i - 1]["content"] = str(i) * 5000
    (folder / "demo.json").write_text(json.dumps(site))
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    env = {"TERRA_LAZY_WRITER": "1"}
    with serve(folder, extra=env):
        pass
    with (
        serve(folder, extra=env) as base,
        sqlite3.connect(folder / "storage/terra.sqlite") as db,
    ):
        client = login(base, (folder / "storage/admin.key").read_text().strip())
        api = base + "/admin/v1/"

        def post(url, body):
            r = client.post(base + "/admin/" + url, json=body, timeout=10)
            r.raise_for_status()
            return r.json() if r.content else None

        db.execute(
            "UPDATE document_bodies SET source='bad' WHERE source=?", ("1" * 5000,)
        )
        db.commit()
        assert client.get(base + "/admin/site", timeout=10).status_code == 503
        page = client.get(api + "pages/2", timeout=10).json()["page"]
        assert page["content"] == "2" * 5000
        patch = {
            k: page[k]
            for k in (
                "parent",
                "title",
                "template",
                "slug",
                "menu",
                "published",
                "start",
                "end",
            )
        }
        patch.update(section="document", content="3" * 5000)
        assert post("v1/document", {"version": 1, "id": 2, "patch": patch}) == 2
        live = post("editorial", {"page": 2, "action": "read"})["live"]
        assert live["content"] == "3" * 5000
        post(
            "editorial",
            {
                "page": 2,
                "action": "save",
                "base": live["base"],
                "title": "Draft",
                "content": "Only draft",
            },
        )
        assert (
            post("editorial", {"page": 2, "action": "read"})["draft"]["content"]
            == "Only draft"
        )
        story = json.dumps([{"type": "paragraph", "text": "Local"}])
        assert (
            post(
                "v1/document",
                {
                    "version": 2,
                    "id": 2,
                    "patch": {"section": "tv", "name": "story", "value": story},
                },
            )
            == 3
        )
        password = post(
            "action", {"action": "create", "name": "writer", "role": "editor"}
        )["key"]
        client = login(base, password)
        denied = client.post(
            api + "document",
            json={
                "version": 3,
                "id": 2,
                "patch": {"section": "tv", "name": "story", "value": None},
            },
            timeout=10,
        )
        assert denied.status_code == 422
        patch["title"] = "Editor change"
        assert post("v1/document", {"version": 3, "id": 2, "patch": patch}) == 4
        db.execute(
            "UPDATE document_bodies SET source=? WHERE source='bad'", ("1" * 5000,)
        )
        db.commit()
    with serve(folder) as base:
        client = login(base, (folder / "storage/admin.key").read_text().strip())
        pages = client.get(base + "/admin/site", timeout=10).json()["pages"]
        assert pages[1]["title"] == "Editor change"
        assert pages[1]["fields"]["story"] == story
        assert [p["content"] for p in pages[:2]] == ["1" * 5000, "3" * 5000]
print("Independent source isolation OK")
