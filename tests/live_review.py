"""Terra side of the four observed reference installation public states."""

import json
import shutil
import subprocess
import tempfile
from pathlib import Path

import requests
from grid_scale import ROOT, login
from replica import serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    site = json.loads((ROOT / "demo.json").read_text())
    site["templates"]["Visit"] = (
        "<article>[[*pagetitle]]|[[$Mark]]|[[*content]]|[[*Season]]</article>"
    )
    site["chunks"]["Mark"] = "CLUB"
    site["variables"] = {
        "Season": {
            "template": "Visit",
            "kind": "text",
            "fallback": "Winter",
            "options": [],
        }
    }
    site["pages"][1].update(
        title="Sketch", slug="sketch", content="First", template="Visit", fields={}
    )
    (folder / "demo.json").write_text(json.dumps(site))
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    with serve(folder) as base:
        owner = login(base, (folder / "storage/admin.key").read_text().strip())
        api = base + "/admin/v1/pages"

        def observe(expected):
            res = requests.get(base + "/sketch", timeout=10, allow_redirects=False)
            if expected is None:
                assert res.status_code == 404
                return
            assert res.status_code == 200
            assert res.text.strip() == expected, res.text[:300]

        def save(**fields):
            item = owner.get(api + "/2", timeout=10).json()
            item["page"].update(fields)
            owner.post(
                api, json=item | {"action": "save"}, timeout=10
            ).raise_for_status()

        observe("<article>Sketch|CLUB|<p>First</p>\n|Winter</article>")
        save(content="Second", fields={"Season": "Spring"})
        edited = "<article>Sketch|CLUB|<p>Second</p>\n|Spring</article>"
        observe(edited)
        save(published=False)
        observe(None)
        save(published=True)
        observe(edited)
print("Four public lifecycle states OK")
