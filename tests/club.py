"""Exercise the club example in a temporary writer and restart it."""

import json
import shutil
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT, serve


def login(password, status=204):
    client = requests.Session()
    api = base + "/admin/v1"

    def csrf():
        client.headers["X-CSRF-TOKEN"] = client.get(
            api + "/session", timeout=10
        ).json()["csrf"]

    csrf()
    response = client.post(api + "/login", json={"password": password}, timeout=10)
    assert response.status_code == status, response.status_code
    csrf()
    return client


with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    shutil.copy(ROOT / "examples/club.json", folder / "demo.json")
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    (folder / "sample.txt").write_text("Sketch")
    password = (folder / "storage/admin.key").read_text().strip()
    with serve(folder) as base:
        owner = login(password)
        for data in (
            {"action": "configure", "enabled": True},
            {"action": "mode", "automatic": True},
        ):
            owner.post(
                base + "/admin/registration", json=data, timeout=10
            ).raise_for_status()
        assert requests.get(base + "/members", timeout=10).status_code == 401
        subprocess.run(
            ["node", ROOT / "tests/club.mjs", base], cwd=work, timeout=60, check=True
        )
    with serve(folder, extra={"TERRA_SCHEMA_MODE": "check"}) as base:
        owner = login(password)
        for path in ("/", "/program", "/booking", "/about"):
            requests.get(base + path, timeout=10).raise_for_status()

        def inbox(**data):
            r = owner.post(base + "/admin/inbox", json=data, timeout=10)
            r.raise_for_status()
            return r.json()

        [row] = inbox(action="export", offset=0)["entries"]
        assert row["attached"] and row["values"] == {
            "artist": "Лина",
            "chair": "Да",
            "location": "Причал",
        }
        assert inbox(action="read", id=row["id"])["attachment"] == "txt:U2tldGNo"
        assert "Лина" not in json.dumps(
            owner.get(base + "/admin/site", timeout=10).json(), ensure_ascii=False
        )
        print("Club restart OK")
