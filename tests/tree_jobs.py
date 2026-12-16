"""Large reviewed branch jobs and reference checkpoints on disposable SQLite."""

import json
import sqlite3
import tempfile
import time
from pathlib import Path

from grid_scale import login, seed
from replica import serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    seed(folder, 305)
    path = folder / "storage/site.json"
    site = json.loads(path.read_text())
    for p in site["pages"][2:]:
        p["parent"] = 2
    site["pages"][1]["content"] = "<a href='/p2/p3?x#f'>child</a>"
    path.write_text(json.dumps(site))
    password = (folder / "storage/admin.key").read_text().strip()
    db_path = folder / "storage/terra.sqlite"

    def post(endpoint, data, status=200):
        r = client.post(base + "/admin/v1/" + endpoint, json=data, timeout=30)
        assert r.status_code == status, (endpoint, r.status_code, r.text[:200])
        if status == 200:
            return r.json()

    def job(root, action, **opts):
        global version
        req = {"ids": [root], "version": version, "change": {"action": action, **opts}}
        plan = post("grid", req)
        assert plan["background"] and len(plan["changes"]) == 304
        req["approval"] = plan["approval"]
        post("grid", req, 422)
        ident = post("queue", req)["id"]
        for _ in range(120):
            task = next(t for t in post("tasks", {}) if t["id"] == ident)
            if task["state"] not in ("queued", "running"):
                break
            time.sleep(0.2)
        assert task["state"] == "done" and task["phase"] == 3, task
        assert task["count"] == 304 and task["version"] == version
        version += 1

    def refs(target):
        return post("references", {"version": version, "id": target})["rows"]

    def trash():
        global version
        post(
            "pages",
            {"version": version, "ids": [306], "action": "batch", "command": "trash"},
        )
        version += 1

    with serve(folder) as base:
        client = login(base, password)
        version = 1
        assert refs(3) == ["page:2"]
        job(2, "copy", parent=1, suffix="-copy", rewrite=True)
        assert refs(307) == ["page:306"]
        trash()
        assert not refs(307)
        job(306, "restore")
        assert refs(307) == ["page:306"]
        trash()
        job(306, "purge")
        assert refs(3) == ["page:2"]
        assert client.get(base + "/admin/v1/pages/306", timeout=10).status_code == 404
    for broken in (False, True):
        with sqlite3.connect(db_path) as db:
            assert db.execute(
                "SELECT revision FROM search_checkpoint WHERE slot=3"
            ).fetchone() == (version,)
            if broken:
                db.execute("UPDATE search_checkpoint SET payload='broken' WHERE slot=3")
        with serve(folder, extra={"TERRA_SCHEMA_MODE": "check"}) as base:
            client = login(base, password)
            assert refs(3) == ["page:2"]
    print("Queued 304-page tree cycles and reference recovery OK")
