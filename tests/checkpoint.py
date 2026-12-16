"""Persist a warm stem index and exercise stale/corrupt fallback on temporary SQLite."""

import json
import shutil
import sqlite3
import subprocess
import tempfile
import time
from pathlib import Path

import requests
from grid_scale import login
from replica import ROOT, serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    site = json.loads((ROOT / "demo.json").read_text())
    site["templates"]["Base"] = "[[Search? &mode=`stem`]]"
    site["pages"][1]["content"] = "turtles swimming"
    for i in range(10, 1040):
        site["pages"].append(
            dict(site["pages"][1], id=i, slug=f"p{i}", content="other")
        )
    (folder / "demo.json").write_text(json.dumps(site))
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    env = {"TERRA_SEARCH_WARM": "1"}

    def wait(version):
        with sqlite3.connect(folder / "storage/terra.sqlite") as db:
            for _ in range(60):
                if db.execute(
                    "SELECT MIN(revision) FROM search_checkpoint WHERE slot IN (1,2) HAVING COUNT(*)=2"
                ).fetchone() == (version,):
                    return
                time.sleep(0.1)
            raise AssertionError("checkpoint")

    with serve(folder, extra=env) as base:
        wait(1)
    with serve(folder, extra=env) as base:
        assert "/about" in requests.get(base + "/?q=turtle", timeout=10).text
        client = login(base, (folder / "storage/admin.key").read_text().strip())
        page = client.get(base + "/admin/v1/pages/2", timeout=10).json()["page"]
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
        patch.update(section="document", content="whales swimming")
        client.post(
            base + "/admin/v1/document",
            json={"id": 2, "version": 1, "patch": patch},
            timeout=10,
        ).raise_for_status()
        assert "/about" not in requests.get(base + "/?q=turtle", timeout=10).text
        wait(2)
    with sqlite3.connect(folder / "storage/terra.sqlite") as db:
        assert db.execute(
            "SELECT slot FROM search_checkpoint WHERE slot BETWEEN 101 AND 132 AND revision=2"
        ).fetchall() == [(103,)]
        assert db.execute(
            "SELECT slot,revision FROM search_checkpoint WHERE slot>=201 ORDER BY slot"
        ).fetchall() == [(201, 2), (202, 1)]
        db.execute(
            "UPDATE search_checkpoint SET payload='broken' WHERE slot IN (103,201)"
        )
    db.close()
    with serve(folder, extra=env) as base:
        assert "/about" in requests.get(base + "/?q=whale", timeout=10).text
    print("Persistent search restart and corruption fallback OK")
