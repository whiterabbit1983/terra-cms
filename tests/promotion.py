"""Promote reviewed content between independent disposable installations."""

import shutil
import subprocess
import tempfile
from copy import deepcopy
from pathlib import Path

import requests
from replica import ROOT, serve


def setup(folder):
    folder.mkdir()
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    return (folder / "storage/admin.key").read_text().strip()


def login(key):
    session = requests.Session()

    def csrf():
        session.headers["X-CSRF-TOKEN"] = session.get(
            base + "/admin/v1/session", timeout=10
        ).json()["csrf"]

    csrf()
    session.post(
        base + "/admin/v1/login", json={"password": key}, timeout=10
    ).raise_for_status()
    csrf()
    return session


def post(route, data, expected=200, client=None):
    r = (client or owner).post(base + "/admin/" + route, json=data, timeout=15)
    assert r.status_code == expected, (route, r.status_code, r.text[:200])
    if expected == 200:
        return r.json()


def snapshot():
    return owner.get(base + "/admin/site", timeout=10).json()


def document(i, parent, slug):
    return {
        "id": i,
        "parent": parent,
        "title": slug,
        "slug": slug,
        "template": "Base",
        "fields": {},
        "published": True,
        "menu": True,
        "content": "Original text",
    }


def workflow(action, client=None, **args):
    return post("editorial", {"action": action, "page": 7, **args}, client=client)


definition = {"kind": "resource", "template": "", "options": [], "fallback": ""}
with tempfile.TemporaryDirectory() as work:
    src, dest = Path(work) / "source", Path(work) / "destination"
    source_key, target_key = setup(src), setup(dest)
    with serve(src, extra={"TERRA_REQUIRED_REVIEW": "editor"}) as base:
        owner = login(source_key)
        editor = login(
            post("action", {"action": "create", "name": "writer", "role": "editor"})[
                "key"
            ]
        )
        site = snapshot()
        site["variables"]["related"] = definition
        site["pages"] += [
            document(6, 1, "travel"),
            document(7, 6, "lake"),
            document(8, 6, "alias"),
            document(9, 6, "go"),
        ]
        site["pages"][-4]["fields"] = {"related": "7", "translation": "group"}
        site["pages"][-2]["resource"] = {"type": "symlink", "target": "7"}
        site["pages"][-1]["resource"] = {"type": "weblink", "target": "7"}
        post("site", site)
        workflow(
            "save",
            editor,
            base=workflow("read")["live"]["base"],
            title="Review",
            content="Reviewed lake text",
            seo={"description": "Lake metadata"},
        )
        workflow("submit", editor, token=workflow("read")["draft"]["token"])
        assert "Original text" in requests.get(base + "/travel/lake", timeout=10).text
        workflow("approve", token=workflow("read")["draft"]["token"])
        version = workflow("publish", token=workflow("read")["draft"]["token"])
        export = {"action": "export", "roots": [6], "version": version}
        post("v1/branches", export, 403, editor)
        bundle = post("v1/branches", export)
        assert len(bundle["pages"]) == 4
        site = snapshot()
        site["pages"][-4]["audience"] = ["*"]
        version = post("site", site)
        post("v1/branches", export | {"version": version}, 422)
    with serve(dest) as base:
        owner = login(target_key)
        site = snapshot()
        site["pages"].append(document(10, 1, "existing"))
        version = post("site", site)
        request = {
            "action": "import",
            "bundle": bundle,
            "version": version,
            "parent": 2,
        }
        post("v1/branches", request, 422)
        site = snapshot()
        site["variables"]["related"] = definition
        site["templates"]["Base"] += "<p>[[*related]]</p>"
        request["version"] = post("site", site)
        outside = deepcopy(request)
        outside["bundle"]["pages"][0]["fields"]["related"] = "2"
        post("v1/branches", outside, 422)
        preview = post("v1/branches", request)
        assert preview["ids"] == {"6": 11, "7": 12, "8": 13, "9": 14}
        changed = deepcopy(request)
        changed["bundle"]["pages"][1]["content"] = "Different text"
        post("v1/branches", changed | {"approval": preview["approval"]}, 409)
        assert len(snapshot()["pages"]) == 6
        version = post("v1/branches", request | {"approval": preview["approval"]})
        post("v1/branches", request | {"approval": preview["approval"]}, 409)
        moved = snapshot()["pages"][-4:]
        assert all(not p["published"] and not p["menu"] for p in moved)
        assert moved[0]["fields"] == {"related": "12"}
        assert moved[1]["seo"]["description"] == "Lake metadata"
        assert requests.get(base + "/about/travel/lake", timeout=10).status_code == 404
        post(
            "v1/pages",
            {
                "version": version,
                "action": "batch",
                "command": "publish",
                "ids": [11, 12, 13, 14],
            },
        )
    with serve(dest) as base:
        for path in ["lake", "alias"]:
            assert (
                "Reviewed lake text"
                in requests.get(base + "/about/travel/" + path, timeout=10).text
            )
        assert (
            "/about/travel/lake"
            in requests.get(base + "/about/travel", timeout=10).text
        )
        assert "Original text" in requests.get(base + "/existing", timeout=10).text
        r = requests.get(base + "/about/travel/go", allow_redirects=False, timeout=10)
        assert r.status_code == 302 and r.headers["Location"] == "/about/travel/lake"
    print("Independent editorial branch promotion OK")
