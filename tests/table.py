"""Server table workflows on a separate temporary site."""

import os
import shutil
import subprocess
import tempfile
import time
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
    previous = os.environ.get("TERRA_TEST_PREVIOUS_BINARY")
    if previous:
        assert not extra
        with serve(folder, binary=Path(previous).resolve()) as base:
            old = login(password)
            original = old.get(base + "/admin/site", timeout=10).json()
            original["pages"][1]["content"] = "Previous binary body"
            old.post(base + "/admin/site", json=original, timeout=10).raise_for_status()
            expected = requests.get(base + "/about", timeout=10).content
            assert b"Previous binary body" in expected
    with serve(folder, extra=extra) as base:
        if previous:
            assert requests.get(base + "/about", timeout=10).content == expected
            print("Pre-table SQLite upgrade OK")
        owner = login(password)

        def post(path, data, status=200, client=None):
            r = (client or owner).post(
                base + "/admin/v1/" + path, json=data, timeout=20
            )
            assert r.status_code == status, (path, r.status_code, r.text[:200])
            if status == 200:
                return r.json()

        def table(**filters):
            return post("table", {"filter": filters})["pages"]

        def ids(**filters):
            return [p["id"] for p in table(**filters)]

        assert 'id="rows"' in owner.get(base + "/admin?table", timeout=10).text
        data = post("table", {"offset": 2, "limit": 2})
        assert data["total"] == 5 and [p["id"] for p in data["pages"]] == [3, 4]
        assert "content" not in data["pages"][0]
        post("table", {"limit": 101}, 400)
        post("table", {"version": 0}, 409)
        assert ids(parent=1, published=True, template="Base") == [2, 3]
        assert ids(parent=3) == [4]
        assert post("incoming", {"id": 3, "version": data["version"]})["rows"] == [
            [4, "parent"]
        ]
        post("incoming", {"id": 3, "version": 0}, 409)
        assert ids(published=False) == [5]
        assert ids(template="Missing") == []
        assert ids(sort=["published", "-id"]) == [5, 4, 3, 2, 1]
        for i in range(6):
            partial = post(
                "table",
                {"offset": i, "limit": 2, "filter": {"sort": ["published", "-id"]}},
            )
            assert [p["id"] for p in partial["pages"]] == [5, 4, 3, 2, 1][i : i + 2]
        assert ids(sort=["parent", "id"]) == [1, 2, 3, 5, 4]
        post("table", {"filter": {"sort": ["id", "-id"]}}, 400)

        def snapshot():
            return owner.get(base + "/admin/site", timeout=10).json()

        def save(data):
            owner.post(base + "/admin/site", json=data, timeout=10).raise_for_status()

        site = snapshot()
        site["variables"]["story"] = {
            "kind": "blocks",
            "template": "",
            "fallback": "",
            "options": [],
        }
        site["variables"]["cost"] = {
            "kind": "number",
            "template": "",
            "fallback": "5",
            "options": [],
        }
        site["pages"][1]["fields"]["cost"] = "10"
        save(site)
        schema = owner.get(base + "/admin/v1/blocks/2", timeout=10).json()
        assert schema["fields"] == {"story": []} and "chunks" not in schema
        request = {"id": 2, "version": schema["version"], "field": "story"}
        assert post("composition", request)["rows"] == []
        post("composition", request | {"field": "cost"}, 404)
        post("composition", request | {"version": 0}, 409)
        assert ids(tv="cost", value="10") == [2]
        assert ids(tv="cost", value="5") == []
        site = snapshot()
        site["pages"][1]["fields"]["cost"] = "20"
        save(site)
        assert ids(tv="cost", value="10") == []
        assert ids(tv="cost", value="20") == [2]
        assert ids(q="#4") == [4] and ids(q="СОСНОВ") == [4]
        assert ids(q="ABOUT", parent=1) == [2]
        assert ids(q="notes", published=False) == [5]
        site = snapshot()
        site["pages"][2]["content"] = "BODY_MARKER"
        save(site)
        assert ids(q="body_marker", body=True) == [3]
        assert ids(q="body_marker") == []

        def detail():
            return owner.get(base + "/admin/v1/pages/2", timeout=10).json()

        def patch(section, status=200, **changes):
            return post(
                "document",
                {
                    "id": 2,
                    "version": detail()["version"],
                    "patch": {"section": section, **changes},
                },
                status,
            )

        proof = post(
            "proof",
            {
                "version": detail()["version"],
                "id": 2,
                "title": "Preview title",
                "content": "**Proof only**",
            },
        )
        assert "<strong>Proof only</strong>" in proof["html"]
        assert "Proof only" not in detail()["page"]["content"]
        before = detail()
        core = {
            k: before["page"][k]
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
        core.update(title="Table page", content="Inline content")
        patch("document", **core)
        assert detail()["page"]["title"] == "Table page"
        assert detail()["page"]["fields"]["cost"] == "20"
        post(
            "document",
            {
                "id": 2,
                "version": before["version"],
                "patch": {"section": "document", **core},
            },
            409,
        )
        patch("tv", 422, name="story", value='[{"type":"@shared","name":"missing"}]')
        patch("tv", 422, name="unknown", value="1")
        patch("tv", 422, name="cost", value="bad")
        assert detail()["page"]["fields"]["cost"] == "20"
        patch("tv", name="cost", value="30")
        assert detail()["page"]["fields"]["cost"] == "30"
        patch("tv", name="cost", value=None)
        assert "cost" not in detail()["page"]["fields"]
        assert detail()["page"]["content"] == "Inline content"
        seo = {
            "title": "",
            "description": "",
            "menutitle": "",
            "longtitle": "",
            "introtext": "",
            "summary": "",
            "noindex": False,
            "hide_search": False,
            "hide_list": False,
            "container": False,
        }
        seo["title"] = "T" * 181
        patch("seo", 422, **seo)
        seo.update(title="Search", menutitle="Short", hide_search=True)
        patch("seo", **seo)
        assert detail()["page"]["seo"]["menutitle"] == "Short"
        assert detail()["page"]["title"] == "Table page"
        site = snapshot()
        site["settings"]["TableLabel"] = "Value"
        save(site)
        keys = post(
            "elements", {"action": "list", "query": "settings:Table", "offset": 0}
        )
        assert keys["keys"] == ["settings:TableLabel"]
        assert (
            post("elements", {"action": "read", "key": keys["keys"][0]})["source"]
            == "Value"
        )
        post(
            "views", {"slot": 1, "filter": {"parent": 1, "q": "page", "sort": ["-id"]}}
        )
        stored = post("views", {"slot": 1})
        assert ids(**stored) == [2]
        post("views", {"slot": 0}, 400)
        limited = owner.post(
            base + "/admin/action",
            json={"action": "create", "name": "reader", "role": "viewer"},
            timeout=10,
        ).json()
        reader = login(limited["key"])
        post("views", {"slot": 1}, 404, reader)
        post("views", {"slot": 1, "clear": True})
        post("views", {"slot": 1}, 404)
        request = {
            "version": detail()["version"],
            "filter": {"parent": 1, "published": True},
            "change": {"action": "visibility", "noindex": True},
            "compact": True,
        }
        plan = post("grid", request)
        assert [c["id"] for c in plan["changes"]] == [2, 3]
        confirmed = request | {"approval": plan["approval"]}
        post("grid", confirmed, 403, reader)
        post("grid", confirmed | {"filter": {"parent": 1}}, 409)
        post("grid", confirmed)
        post("grid", confirmed, 409)
        assert detail()["page"]["seo"]["noindex"]

        def job():
            data = {
                "version": detail()["version"],
                "filter": {"parent": 1, "published": True},
                "change": {"action": "replace", "find": "Inline", "replace": "Queued"},
            }
            return data | {"approval": post("grid", data)["approval"]}

        queued = job()
        post("queue", queued, 403, reader)
        post("queue", request, 409)
        job_id = post("queue", queued)["id"]
        for _ in range(25):
            if detail()["page"]["content"] == "Queued content":
                break
            time.sleep(0.4)
        else:
            raise AssertionError(job_id)
        assert detail()["version"] == queued["version"] + 1

        def states():
            return {j["id"]: j["state"] for j in post("tasks", {})}

        assert states()[job_id] == "done"
        post("tasks", {}, 403, reader)
        post("tasks", {"cancel": job_id}, 409)
        payload = {
            "version": detail()["version"],
            "ids": [2],
            "change": {"action": "undo"},
        }
        payload["approval"] = post("grid", payload)["approval"]
        cancel_id = post("queue", payload)["id"]
        post("tasks", {"cancel": cancel_id})
        assert states()[cancel_id] == "cancelled"
        post("tasks", {"cancel": cancel_id}, 409)
        assert detail()["page"]["content"] == "Queued content"
        post("grid", payload)
        assert detail()["page"]["content"] == "Inline content"
        assert detail()["page"]["seo"]["noindex"]
        patch("tv", 422, name="cost")
        site = snapshot()
        site["object_denials"] = {"3": {"viewer": ["read"]}}
        site["pages"][3]["fields"]["cost"] = "222"
        save(site)
        limited = post("table", {}, client=reader)
        assert [p["id"] for p in limited["pages"]] == [1, 2, 5]
        for criteria in [
            {"q": "BODY_MARKER", "body": True},
            {"tv": "cost", "value": "222"},
            {"parent": 3},
        ]:
            assert post("table", {"filter": criteria}, client=reader)["total"] == 0
        post(
            "document",
            {
                "id": 2,
                "version": limited["version"],
                "patch": {"section": "tv", "name": "cost", "value": "90"},
            },
            403,
            reader,
        )
        assert reader.get(base + "/admin/v1/pages/4", timeout=10).status_code == 404
        post("views", {"slot": 4, "filter": {"q": "#2"}})
        extra_user = login(password)
        pending = {
            "version": detail()["version"],
            "ids": [2],
            "change": {"action": "visibility", "noindex": False},
        }
        pending["approval"] = post("grid", pending)["approval"]
        expired = post("queue", pending, client=extra_user)["id"]
        extra_user.post(
            base + "/admin/v1/logout", json={}, timeout=10
        ).raise_for_status()
        for _ in range(25):
            if states().get(expired) == "expired":
                break
            time.sleep(0.4)
        assert states()[expired] == "expired"
        assert detail()["page"]["seo"]["noindex"]
        print("Scope, queue revocation and TV index isolation OK")
    with serve(folder, extra={**extra, "TERRA_SCHEMA_MODE": "check"}) as base:
        owner = login(password)
        assert ids(**post("views", {"slot": 4})) == [2]
        assert states()[cancel_id] == "cancelled" and states()[job_id] == "done"
print("Server table OK")
