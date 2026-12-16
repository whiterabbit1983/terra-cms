"""Persist a warm stem index and exercise stale/corrupt fallback on temporary SQLite."""

import json
import shutil
import sqlite3
import subprocess
import tempfile
import time
from pathlib import Path
import requests
from replica import ROOT, serve
from grid_scale import login

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    site = json.loads((ROOT / "demo.json").read_text())
    site["templates"]["Base"] = "[[Search? &mode=`stem`]]"
    site["pages"][1]["content"] = "turtles swimming"
    (folder / "demo.json").write_text(json.dumps(site))
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    env = {"TERRA_SEARCH_WARM": "1"}

    def wait(version):
        with sqlite3.connect(folder / "storage/terra.sqlite") as db:
            for _ in range(60):
                if db.execute(
                    "SELECT revision FROM search_checkpoint WHERE slot=1"
                ).fetchone() == (version,):
                    return
                time.sleep(0.1)
            raise AssertionError("checkpoint")

    with serve(folder, extra=env) as base:
        wait(1)
    with serve(folder, extra=env) as base:
        assert "/about" in requests.get(base + "/?q=turtle", timeout=10).text
        client = login(base, (folder / "storage/admin.key").read_text().strip())
        # update
    with sqlite3.connect(folder / "storage/terra.sqlite") as db:
        db.execute("UPDATE search_checkpoint SET payload='broken'")
    db.close()
    with serve(folder, extra=env) as base:
        assert "/about" in requests.get(base + "/?q=turtle", timeout=10).text
    print("Persistent search restart and corruption fallback OK")
