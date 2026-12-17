"""Compare Terra's manager actions with the recorded reference processor states."""

import json
import shutil
import subprocess
import tempfile
from pathlib import Path

from grid_scale import ROOT, login
from replica import serve

observations = json.loads((ROOT / "docs/tree-fixture.json").read_text())
with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    shutil.copy(ROOT / "setup.sh", folder)

    def page(i, title, parent, published):
        return {
            "id": i,
            "title": title,
            "parent": parent,
            "slug": title.lower() if parent else "",
            "published": published,
            "content": "sample",
            "template": "Base",
            "fields": {},
            "menu": False,
        }

    site = {
        "version": 1,
        "templates": {"Base": "[[*content]]"},
        "chunks": {},
        "pages": [
            page(1, "Home", 0, True),
            page(2, "Routes", 1, True),
            page(3, "Pines", 2, True),
            page(4, "Notes", 2, False),
        ],
    }
    (folder / "demo.json").write_text(json.dumps(site))
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    with serve(folder) as base:
        client = login(base, (folder / "storage/admin.key").read_text().strip())

        def snapshot():
            return client.get(base + "/admin/site", timeout=10).json()

        def verify(index):
            expected = [
                (p["id"], p["parent"] or 1, p["published"], p["deleted"])
                for p in observations[index]["rows"]
            ]
            actual = [
                (
                    p["id"],
                    p["parent"],
                    int(p["published"]),
                    int(p.get("deleted", False)),
                )
                for p in snapshot()["pages"]
                if p["id"] != 1
            ]
            assert actual == expected, (index, actual, expected)

        def post(path, body):
            r = client.post(base + "/admin/v1/" + path, json=body, timeout=10)
            r.raise_for_status()
            return r.json()

        def grid(action, **options):
            data = {
                "version": snapshot()["version"],
                "ids": [2],
                "change": {"action": action} | options,
            }
            plan = post("grid", data)
            post("grid", data | {"approval": plan["approval"]})

        verify(0)
        grid("copy", parent=1, suffix="-short", descendants=[], preserve=True)
        verify(1)
        grid("copy", parent=1, suffix="-full", preserve=True)
        verify(2)
        grid("copy", parent=1, suffix="-draft")
        verify(3)
        for i, (command, id) in enumerate(
            [
                ("trash", 2),
                ("restore", 2),
                ("trash", 3),
                ("trash", 2),
                ("restore", 2),
                ("trash", 2),
            ],
            4,
        ):
            if command == "restore":
                grid("restore")
            else:
                post(
                    "pages",
                    {
                        "version": snapshot()["version"],
                        "ids": [id],
                        "action": "batch",
                        "command": command,
                    },
                )
            verify(i)
        grid("purge")
        verify(10)
print("11 tree states agree on IDs, normalized parent and publication/trash flags")
