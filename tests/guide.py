"""Render the snippets shipped in both user manuals on disposable installations."""

import re
import shutil
import subprocess
import tempfile
from pathlib import Path

import requests
from grid_scale import login
from replica import ROOT, serve


def snippets(path, language):
    return re.findall(
        rf"^```{language}\n(.*?)\n```", path.read_text(), re.MULTILINE | re.DOTALL
    )


def exercise(folder, suffix):
    manual = ROOT / "docs/guide"
    (basic,) = snippets(ROOT / ("README" + suffix), "html")
    (article,) = snippets(manual / ("editing" + suffix), "markdown")
    story, rows = snippets(manual / ("design" + suffix), "html")
    card, loop = rows.splitlines()
    for name in ("demo.json", "setup.sh"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    with serve(folder) as base:
        client = login(base, (folder / "storage/admin.key").read_text().strip())
        site = client.get(base + "/admin/site", timeout=10).json()
        site["templates"].update(Basic=basic, Story=story, Cards=loop)
        site["chunks"]["Card"] = card
        for key, kind, template, options in [
            ("story", "blocks", "Story", []),
            ("cards", "repeater", "Cards", ["title", "price:number"]),
        ]:
            site.setdefault("variables", {})[key] = {
                "kind": kind,
                "template": template,
                "fallback": "",
                "options": options,
            }
        for i, (slug, template, fields) in enumerate(
            [
                ("open-day", "Base", {}),
                ("basic", "Basic", {}),
                (
                    "story",
                    "Story",
                    {"story": '[{"type":"paragraph","text":"Story row"}]'},
                ),
                ("cards", "Cards", {"cards": '[{"title":"A card","price":"42"}]'}),
            ],
            6,
        ):
            site["pages"].append(
                {
                    "id": i,
                    "parent": 1,
                    "title": "Guide",
                    "slug": slug,
                    "template": template,
                    "fields": fields,
                    "content": article,
                    "published": i != 6,
                    "menu": False,
                }
            )
        saved = client.post(base + "/admin/site", json=site, timeout=10)
        saved.raise_for_status()
        assert requests.get(base + "/open-day", timeout=10).status_code == 404
        site["version"] = saved.json()
        site["pages"][5]["published"] = True
        client.post(base + "/admin/site", json=site, timeout=10).raise_for_status()
        for path, expected in [
            ("open-day", 'href="/about"'),
            ("basic", "<h1>Guide</h1>"),
            ("story", "Story row"),
            ("cards", "<p>42</p>"),
        ]:
            response = requests.get(base + "/" + path, timeout=10)
            response.raise_for_status()
            assert expected in response.text, (path, response.text[:200])


for suffix in (".md", ".ru.md"):
    with tempfile.TemporaryDirectory() as work:
        exercise(Path(work), suffix)
print("Bilingual guide: draft, publication, layouts, blocks and repeaters OK")
