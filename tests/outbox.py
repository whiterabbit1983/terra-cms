"""Exercise SMTP exhaustion, administrator retry after restart."""

import json
import re
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

import mailbox_fixture
from grid_scale import login
from replica import ROOT, serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    site = json.loads((ROOT / "examples/club.json").read_text())
    site["webforms"]["club"]["handlers"] = ["email"]
    (folder / "demo.json").write_text(json.dumps(site))
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    env = {"TERRA_FORM_NOTIFY": "desk@example.test"}
    sink = mailbox_fixture.start(env)
    sink.reject = True
    password = (folder / "storage/admin.key").read_text().strip()

    def deliveries(action="list", **kw):
        r = owner.post(
            base + "/admin/deliveries", json={"action": action, **kw}, timeout=5
        )
        r.raise_for_status()
        return r.json()

    try:
        with serve(folder, extra=env) as base:
            owner = login(base, password)
            raw = owner.get(base + "/booking", timeout=10).text
            data = dict(re.findall(r'name="(_[a-z]+)" value="([^"]+)"', raw))
            data.update(artist="Private", location="Рынок")
            assert (
                owner.post(
                    base + "/account/forms/club", data=data, timeout=10
                ).status_code
                == 201
            )
            for _ in range(50):
                [row] = deliveries()
                if row["state"] == "failed":
                    break
                time.sleep(0.25)
            assert row["attempts"] == 3 and deliveries("summary")[0]["count"] == 1
            assert sink.messages.empty()
        sink.reject = False
        with serve(folder, extra=env) as base:
            owner = login(base, password)
            assert deliveries("retry", id=row["id"])
            addr, text = sink.messages.get(timeout=6)
            assert (
                addr == env["TERRA_FORM_NOTIFY"]
                and "Private" not in text
                and data["_receipt"] in text
            )
        print("Form delivery exhaustion and restart retry OK")
    finally:
        sink.shutdown()
        sink.server_close()
