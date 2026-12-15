"""Rebuild the homepage of the optional pottery studio via manager controls."""

import json
import shutil
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT, serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    shutil.copy(ROOT / "examples/studio.json", folder / "demo.json")
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    seed = folder / "storage/site.json"
    initial = json.loads(seed.read_text())
    initial["pages"][0]["fields"]["story"] = "[]"
    seed.write_text(json.dumps(initial, ensure_ascii=False))
    with serve(folder) as base:
        assert "Первая встреча" not in requests.get(base + "/", timeout=10).text
        subprocess.run(
            ["node", ROOT / "tests/studio.mjs", base], cwd=work, timeout=60, check=True
        )
    with serve(folder) as base:
        for path, markers in {
            "/": [
                "Первая встреча",
                "Записаться в студию",
                "2400",
                "3200",
                "text-align:center",
                "background-color:#f3e7d6",
            ],
            "/classes": ["terra-columns", "/classes/cup", "/classes/wheel"],
            "/classes/cup": ["Ручная лепка", "2400", "Записаться в студию"],
            "/classes/wheel": ["центрировать глину", "3200"],
            "/studio": ["terra-hide-phone", "Гончарный переулок"],
            "/booking": ["/account/forms/booking", "Электронная почта"],
        }.items():
            response = requests.get(base + path, timeout=10)
            response.raise_for_status()
            for marker in markers:
                assert marker in response.text, (path, marker)
    print("Studio showcase OK")
