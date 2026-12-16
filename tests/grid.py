"""Resource table workflows on a separate temporary site."""

import os
import shutil
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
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
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    password = (folder / "storage/admin.key").read_text().strip()
    extra = {}
    if url := os.environ.get("TERRA_TEST_DATABASE_URL"):
        extra["TERRA_DATABASE_URL"] = url
    with serve(folder, extra=extra) as base:
        owner = login(password)

        def snapshot():
            r = owner.get(base + "/admin/site", timeout=10)
            r.raise_for_status()
            return r.json()

        site = snapshot()

        def send(change, ids=(2, 3), status=200, **opts):
            r = owner.post(
                base + "/admin/v1/grid",
                json={"version": site["version"], "ids": ids, "change": change, **opts},
                timeout=15,
            )
            assert r.status_code == status, (r.status_code, r.text[:300])
            if status == 200:
                return r.json()

        def apply(change, ids=(2, 3)):
            global site
            review = send(change, ids)
            assert snapshot()["version"] == site["version"]
            send(change, ids, 409, approval="bad")
            site = send(change, ids, approval=review["approval"])
            assert snapshot()["version"] == site["version"]
            return review

        site["variables"].update(
            cost={"kind": "number", "fallback": "", "options": [], "template": "Grid"},
            badge={
                "kind": "text",
                "fallback": "default",
                "options": [],
                "template": "",
            },
        )
        for item in site["pages"][1:3]:
            item["content"] = "Лето · Лето"
        site["templates"]["Grid"] = "Grid [[*title]]"
        owner.post(base + "/admin/site", json=site, timeout=10).raise_for_status()
        site = snapshot()

        def page(i):
            return next(p for p in site["pages"] if p["id"] == i)

        change = {"action": "template", "name": "Grid"}
        send(change, [2, 99], 422)
        send(change, [2, 2], 422)
        send(dict(change, name="Missing"), status=422)
        old = site["version"]
        apply(change)
        assert page(2)["template"] == page(3)["template"] == "Grid"
        send(change, status=409, version=old)
        move = {"action": "move", "parent": 2}
        send(dict(move, parent=4), [3], 422)
        send(move, [1], 422)
        moved = apply(move, [3, 4])
        assert page(3)["parent"] == 2 and page(4)["parent"] == 3
        assert moved["changes"][1]["changes"]["path"] == [
            "/routes/pines",
            "/about/routes/pines",
        ]
        copy = {"action": "copy", "parent": 1, "suffix": "-copy"}
        send(copy, [2, 3], 422)
        send(dict(copy, suffix=""), [2], 422)
        apply(copy, [2, 5])
        assert page(6)["slug"] == "about-copy" and page(9)["slug"] == "notes-copy"
        assert page(8)["parent"] == 7 and page(7)["parent"] == 6
        assert all(
            not page(i)["published"] and not page(i)["menu"] for i in range(6, 10)
        )
        dates = {"action": "schedule", "start": 2100000000, "end": 2200000000}
        send(dict(dates, end=200), status=422)
        apply(dates)
        assert page(2)["published"] and page(3)["start"] == dates["start"]
        assert requests.get(base + "/about", timeout=10).status_code == 404
        apply(dict(dates, start=0, end=0))
        assert requests.get(base + "/about", timeout=10).status_code == 200
        vis = {
            "action": "visibility",
            "menu": False,
            "noindex": True,
            "hide_list": True,
            "title": "Title",
        }
        send(dict(vis, title="a" * 181), status=422)
        apply(vis)
        assert not page(2)["menu"] and page(3)["seo"]["noindex"]
        apply(
            {
                "action": "visibility",
                "hide_search": True,
                "omit_sitemap": True,
                "description": "Desc",
            }
        )
        assert page(2)["seo"]["title"] == "Title" and page(3)["seo"]["hide_list"]
        fields = {"action": "fields", "values": [["badge", ""], ["cost", "100"]]}
        send(fields, [2, 5], 422)
        send(dict(fields, values=[["badge", "new"], ["cost", "bad"]]), status=422)
        send(dict(fields, values=[["badge", "new"], ["badge", None]]), status=422)
        assert "badge" not in snapshot()["pages"][1]["fields"]
        apply(fields)
        assert page(3)["fields"]["badge"] == ""
        apply(dict(fields, values=[["badge", None], ["cost", "250"]]))
        assert "badge" not in page(3)["fields"] and page(2)["fields"]["cost"] == "250"
        replace = {"action": "replace", "find": "Лето", "replace": "$& Зима"}
        send(dict(replace, find=""), status=422)
        send(dict(replace, find="лето"), status=422)
        send(dict(replace, replace="a" * 4097), status=422)
        apply(replace)
        assert page(2)["content"] == page(3)["content"] == "$& Зима · $& Зима"
        assert page(6)["content"] == "Лето · Лето"
        undo = {"action": "undo"}
        apply(undo)
        assert page(2)["content"] == page(3)["content"] == "Лето · Лето"
        apply(dict(copy, suffix="-other"), [3])
        send(undo, [10], 422)
        apply(undo, [10, 11])
        assert page(10)["deleted"] and page(11)["deleted"] and not page(3)["deleted"]
        limited = owner.post(
            base + "/admin/action",
            json={"action": "create", "name": "writer", "role": "editor"},
            timeout=10,
        ).json()
        writer = login(limited["key"])
        data = {
            "ids": [2, 3],
            "change": replace,
            "version": site["version"],
            "compact": True,
        }
        url = base + "/admin/v1/grid"
        assert writer.post(url, json=data, timeout=10).status_code == 403
        pref = {"action": "prefer", "attribute": "grid1", "choice": "%7B%7D"}
        assert owner.post(base + "/admin/desk", json=pref, timeout=10).ok
        assert (
            owner.post(
                base + "/admin/desk", json=dict(pref, choice="</script>"), timeout=10
            ).status_code
            == 422
        )
        assert pref["choice"] in owner.get(base + "/admin?workspace", timeout=10).text
        assert (
            pref["choice"] not in writer.get(base + "/admin?workspace", timeout=10).text
        )
        another = login(password)
        token = send(replace)["approval"]
        data["approval"] = token
        assert writer.post(url, json=data, timeout=10).status_code == 403
        assert owner.post(url, json=data | {"ids": [2]}, timeout=10).status_code == 409

        def race(client):
            return client.post(url, json=data, timeout=15)

        with ThreadPoolExecutor(2) as pool:
            responses = list(pool.map(race, [owner, another]))
        assert sorted(r.status_code for r in responses) == [200, 409]
        assert next(r.json() for r in responses if r.ok) == site["version"] + 1
        site = snapshot()
        assert all(page(i)["content"] == "$& Зима · $& Зима" for i in [2, 3])
        print("Grid access, preferences and competing commits OK")
    with serve(folder, extra={**extra, "TERRA_SCHEMA_MODE": "check"}) as base:
        owner = login(password)
        assert site["version"] == snapshot()["version"]
        apply(undo)
        assert all(page(i)["content"] == "Лето · Лето" for i in [2, 3])
        print("Grid recovery after restart OK")
        page(2)["audience"] = ["*"]
        page(5)["published"] = True
        owner.post(base + "/admin/site", json=site, timeout=10).raise_for_status()
        site = snapshot()
        private_version = site["version"]
        send(dict(move, parent=1), [3], 422)
        send(dict(move, parent=2), [5], 422)
        send(copy, [3], 422)
        assert private_version == snapshot()["version"]
        assert requests.get(base + "/about/routes", timeout=10).status_code == 401
        assert requests.get(base + "/notes", timeout=10).status_code == 200
        print("Grid inherited visitor boundaries OK")
print("Grid OK")
