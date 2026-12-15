"""Content tools on a separate temporary site."""

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT, serve


def login(password):
    client = requests.Session()
    api = base + "/admin/v1"

    def csrf():
        client.headers["X-CSRF-TOKEN"] = client.get(
            api + "/session", timeout=10
        ).json()["csrf"]

    csrf()
    client.post(
        api + "/login", json={"password": password}, timeout=10
    ).raise_for_status()
    csrf()
    return client


with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    password = (folder / "storage/admin.key").read_text().strip()
    extra = {}
    if url := os.environ.get("TERRA_TEST_DATABASE_URL"):
        extra["TERRA_DATABASE_URL"] = url
    with serve(folder, extra=extra) as base:
        owner = login(password)
        api = base + "/admin/v1/pages"

        def get(page=2):
            return owner.get(api + "/" + str(page), timeout=10).json()

        site = owner.get(base + "/admin/site", timeout=10).json()
        site["variables"]["stock"] = {
            "template": "",
            "kind": "number",
            "fallback": "1",
            "options": [],
        }
        owner.post(base + "/admin/site", json=site, timeout=10).raise_for_status()
        version = get()["version"]

        def tv(status, **args):
            payload = {
                "version": version,
                "action": "tv",
                "ids": [2, 3],
                "name": "stock",
                "reset": False,
            } | args
            r = owner.post(api, json=payload, timeout=10)
            assert r.status_code == status, r.text
            if status == 200:
                return r.json()

        tv(422, value="abc")
        tv(422, ids=[2, 2], value="3")
        tv(422, reset=True, value="3")
        assert "stock" not in get()["page"]["fields"]
        v = tv(200, value="9")
        tv(409, value="4")
        assert all(get(i)["page"]["fields"]["stock"] == "9" for i in [2, 3])
        version = v
        version = tv(200, reset=True)
        assert all("stock" not in get(i)["page"]["fields"] for i in [2, 3])

        def action(op, **args):
            r = owner.post(
                base + "/admin/action", json=dict(action=op, **args), timeout=10
            )
            r.raise_for_status()
            return r.json()

        png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYGAAAAAEAAH2FzhVAAAAAElFTkSuQmCC"
        ids = [action("upload", name=f"dot{i}.png", data=png) for i in range(2)]
        assert not action("describe", ids=[ids[0], 99999], alt="lost")
        assert not action("media")[0]["alt"]
        assert action("describe", ids=ids, alt='Точка "1"')
        for image in ids:
            action("crop", id=image, x=50, y=50)
        assert all(m["x"] == 50 and m["alt"] == 'Точка "1"' for m in action("media"))
        routes = action("link_audit")
        assert [2, "/about", True] in routes["routes"]
        assert routes["version"] == version
        snapshot = owner.get(base + "/admin/site", timeout=10).json()

        def verify(status):
            r = owner.post(base + "/admin/preflight", json=snapshot, timeout=10)
            assert r.status_code == status, r.text
            if status == 200:
                return r.json()

        assert verify(200)["count"] == 0
        snapshot["pages"][1]["content"] = "Preflight only"
        assert verify(200)["count"] > 0
        assert (
            get()["version"] == version and get()["page"]["content"] != "Preflight only"
        )
        snapshot["version"] -= 1
        verify(409)
        snapshot["version"] = version
        snapshot["pages"][1]["title"] = ""
        verify(422)

        def branches(status=200, **args):
            r = owner.post(
                base + "/admin/v1/branches",
                json={"action": "export", "version": version, **args},
                timeout=10,
            )
            assert r.status_code == status, r.text
            if status == 200:
                return r.json()

        branches(422, roots=[3, 4])
        branches(422, roots=[1])
        branches(409, roots=[2], version=version - 1)
        bundle = branches(roots=[3, 5])
        assert [(p["id"], p["parent"]) for p in bundle["pages"]] == [
            (3, 0),
            (4, 3),
            (5, 0),
        ]
        req = {"action": "import", "bundle": bundle, "parent": 2}
        plan = branches(**req)
        assert [p["id"] for p in plan["pages"]] == [6, 7, 8]
        assert plan["pages"][1]["parent"] == 6
        assert get()["version"] == version
        branches(409, **req, approval="bad")
        branches(422, action="import", bundle=bundle, parent=1)
        version = branches(**req, approval=plan["approval"])
        assert get(7)["page"]["parent"] == 6
        assert not get(6)["page"]["published"]
    print("Content tools OK")
