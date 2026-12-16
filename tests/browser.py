"""Run Firefox on isolated local content with a generated installation key."""

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from replica import ROOT, serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    if "--table" in sys.argv:
        seed = folder / "storage/site.json"
        site = json.loads(seed.read_text())
        site["templates"]["Base"] += "[[Blocks? &field=`story`]]"
        site.setdefault("variables", {})["story"] = {
            "kind": "blocks",
            "options": [],
            "template": "",
            "fallback": "",
        }
        site["block_library"] = {
            "Promo": {
                "field": "story",
                "data": json.dumps([{"type": "paragraph", "text": "Linked promo"}]),
            }
        }
        seed.write_text(json.dumps(site))
    with serve(folder) as base:
        subprocess.run(
            [
                "node",
                ROOT
                / (
                    "tests/engines.mjs"
                    if "--engines" in sys.argv
                    else "tests/table.mjs"
                    if "--table" in sys.argv
                    else "tests/grid.mjs"
                    if "--grid" in sys.argv
                    else "tests/queries.mjs"
                    if "--queries" in sys.argv
                    else "tests/seo.mjs"
                    if "--seo" in sys.argv
                    else "tests/staff.mjs"
                    if "--staff" in sys.argv
                    else "tests/library.mjs"
                    if "--library" in sys.argv
                    else "tests/themes.mjs"
                    if "--themes" in sys.argv
                    else "tests/workspace.mjs"
                    if "--workspace" in sys.argv
                    else "tests/builder.mjs"
                    if "--builder" in sys.argv
                    else "tests/editorial.mjs"
                ),
                base,
            ],
            cwd=work,
            check=True,
            timeout=180 if "--engines" in sys.argv else 90,
        )
