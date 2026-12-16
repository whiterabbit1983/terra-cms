"""Kill only the spawned temporary writer; verify durable state on strict restart."""

import shutil
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import requests
from grid_scale import login
from replica import ROOT, serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    password = (folder / "storage/admin.key").read_text().strip()
    child = []
    body = "AFTER_CRASH " * 500
    with serve(folder, on_start=child.append) as base:
        client = login(base, password)
        item = client.get(base + "/admin/v1/pages/2", timeout=10).json()
        patch = {
            k: item["page"][k]
            for k in (
                "title",
                "content",
                "slug",
                "parent",
                "template",
                "menu",
                "published",
                "start",
                "end",
            )
        }
        patch.update(section="document", content=body)
        response = client.post(
            base + "/admin/v1/document",
            json={"version": item["version"], "id": 2, "patch": patch},
            timeout=10,
        )
        response.raise_for_status()
        version = response.json()
        assert version == item["version"] + 1
        # Model the uncertain interval between claiming a task and recording its outcome.
        # This is not a timed kill inside a database transaction.
        with sqlite3.connect(folder / "storage/terra.sqlite") as db:
            db.execute(
                "INSERT INTO grid_jobs VALUES('fixture','root','expired',0,'running','pending',?)",
                (version,),
            )
        db.close()
        child[0].kill()
        assert child[0].wait(timeout=10) == -9
    with serve(folder, extra={"TERRA_SCHEMA_MODE": "check"}) as base:
        client = login(base, password)
        assert requests.get(base + "/account/ready", timeout=5).status_code == 204
        item = client.get(base + "/admin/v1/pages/2", timeout=10).json()
        assert item["version"] == version and item["page"]["content"] == body
        assert "AFTER_CRASH" in requests.get(base + "/about", timeout=10).text
        [task] = client.post(base + "/admin/v1/tasks", json={}, timeout=10).json()
        assert task["state"] == "interrupted"
    with sqlite3.connect(folder / "storage/terra.sqlite") as db:
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert db.execute("SELECT payload,login FROM grid_jobs").fetchone() == ("", "")
        assert db.execute(
            "SELECT COUNT(*) FROM resource_versions WHERE version=?", (version,)
        ).fetchone() == (1,)
    db.close()
    print("SIGKILL restart and interrupted-task cleanup OK")
