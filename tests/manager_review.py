"""Exercise Terra's administrative counterparts to the reference processor run."""

import shutil
import subprocess
import tempfile
from pathlib import Path

from grid_scale import ROOT, login
from replica import serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    with serve(folder) as base:
        client = login(base, (folder / "storage/admin.key").read_text().strip())

        def snapshot():
            return client.get(base + "/admin/site", timeout=10).json()

        def post(path, body):
            r = client.post(base + "/admin/v1/" + path, json=body, timeout=10)
            assert r.status_code == 200, (r.status_code, r.text[:200])
            return r.json()

        def state(id, published, deleted=False):
            row = next(p for p in snapshot()["pages"] if p["id"] == id)
            assert (
                row["published"] == published and row.get("deleted", False) == deleted
            )
            assert row["content"] == "sample"

        def batch(command):
            post(
                "pages",
                {
                    "version": snapshot()["version"],
                    "action": "batch",
                    "ids": [6],
                    "command": command,
                },
            )

        page = {
            "id": 6,
            "parent": 1,
            "slug": "field-notes",
            "title": "Field notes",
            "content": "sample",
            "published": False,
            "menu": False,
            "template": "Base",
            "fields": {},
        }
        post(
            "pages", {"version": snapshot()["version"], "action": "save", "page": page}
        )
        state(6, False)
        batch("publish")
        state(6, True)
        copy = {
            "version": snapshot()["version"],
            "ids": [6],
            "change": {"action": "copy", "parent": 1, "suffix": "-copy"},
        }
        plan = post("grid", copy)
        post("grid", copy | {"approval": plan["approval"]})
        state(7, False)
        state(6, True)
        batch("unpublish")
        state(6, False)
        batch("trash")
        state(6, False, True)
        batch("restore")
        state(6, False)
        batch("publish")
        state(6, True)
        state(7, False)
print(
    "Administrative lifecycle: draft, publish, copy, unpublish, trash, restore, republish OK"
)
