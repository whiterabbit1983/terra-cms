"""Verify components between independent disposable installations."""

import json
import os
import shutil
import subprocess
import tempfile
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


with tempfile.TemporaryDirectory() as work:
    folder = Path(work) / "site"
    password = setup(folder)
    extra = {}
    if url := os.environ.get("TERRA_TEST_DATABASE_URL"):
        extra["TERRA_DATABASE_URL"] = url
    with serve(folder, extra=extra) as base:
        owner = login(password)
        pkg = json.loads((ROOT / "target/packages/stamp.json").read_text())
        bundle = {
            "format": 2,
            "description": "Studio components",
            "templates": {"Kit": "[[*title]] [[$LabelKit]]"},
            "chunks": {"LabelKit": "Hello"},
        }

        def install(data, status=200, **changes):
            return post(
                "packages",
                {"action": "install", "package": {**pkg, "bundle": data, **changes}},
                status,
            )

        def plan(**changes):
            return {"name": pkg["name"], "version": snapshot()["version"], **changes}

        route = "packages/provision"
        install({**bundle, "format": 3}, 422)
        install({**bundle, "description": "x" * 1025}, 422)
        bundle["variables"] = {
            "fee": {"template": "Kit", "kind": "number", "fallback": "", "options": []}
        }
        install({**bundle, "format": 1, "description": ""}, 422)
        bundle["models"] = {
            "Lesson": {"template": "Kit", "label": "Session", "required": ["fee"]}
        }
        bundle["settings"] = {"kitLabel": "Session"}
        bundle["setting_specs"] = {
            "kitLabel": {
                "group": "Kit",
                "label": "Name",
                "kind": "text",
                "required": True,
            }
        }
        demo = {"slug": "lessons", "title": "Lessons", "template": "Kit"}
        install({**bundle, "examples": [{**demo, "parent": 1}]}, 422)
        bundle["examples"] = [
            demo,
            {
                **demo,
                "parent": 1,
                "slug": "cup",
                "model": "Lesson",
                "fields": {"fee": "15"},
            },
        ]
        install(bundle)
        review = post(route, plan())
        assert "variables:fee" in review["items"]
        assert len(review["items"]) == 8 and review["items"][-1].endswith("/cup")
        assert review["bundle"]["description"] == "Studio components"
        assert "Kit" not in snapshot()["templates"]
        post(route, plan(approval=review["approval"]))
        assert snapshot()["chunks"]["LabelKit"] == "Hello"
        assert snapshot()["variables"]["fee"]["kind"] == "number"
        assert snapshot()["models"]["Lesson"]["required"] == ["fee"]
        assert snapshot()["setting_specs"]["kitLabel"]["required"]
        first, child = snapshot()["pages"][-2:]
        assert (
            child["parent"] == first["id"]
            and not child["menu"]
            and not child["published"]
        )
        assert requests.get(base + "/lessons", timeout=5).status_code == 404
        collision = post(route, plan())
        assert "templates:Kit" in collision["conflicts"]
        post(route, plan(approval=collision["approval"]), 409)
        install(
            {"chunks": {"Fresh": "text"}}, name="Dependent", requires={"Missing": "^1"}
        )
        blocked = post(route, plan(name="Dependent"))
        assert "requires:Missing ^1" in blocked["conflicts"]
        assert "Fresh" not in snapshot()["chunks"]
        updated = {**bundle, "chunks": {"LabelKit": "Changed"}}
        install(updated, version="2.1.0")
        update = post(route, plan(update=True))
        assert not update["conflicts"] and len(update["items"]) == 6
        post(route, plan(update=True, approval=update["approval"]))
        assert snapshot()["chunks"]["LabelKit"] == "Changed"
        assert snapshot()["pages"][-1] == child
        post(
            "v1/config",
            {
                "version": snapshot()["version"],
                "changes": [{"key": "chunks:LabelKit", "source": "Local"}],
            },
        )
        install(bundle, version="2.2.0")
        refused = post(route, plan(update=True))
        assert "chunks:LabelKit" in refused["conflicts"]
        post(route, plan(update=True, approval=refused["approval"]), 409)
        assert snapshot()["chunks"]["LabelKit"] == "Local"
        install({"chunks": {"Extra": "x"}}, name="Client", requires={"Stamp": "*"})
        post("packages", {"action": "remove", "name": "Stamp"}, 422)
        for name in ["Client", "Dependent", "Stamp"]:
            post("packages", {"action": "remove", "name": name})
        assert snapshot()["chunks"]["LabelKit"] == "Local"
        exchange = "components"

        def components(action, **args):
            return {"action": action, "version": snapshot()["version"], **args}

        out = post(
            exchange, components("export", keys=["chunks:LabelKit", "variables:fee"])
        )
        assert out["format"] == 2 and out["chunks"]["LabelKit"] == "Local"
        post(exchange, components("export", keys=["plugins:Foo"]), 422)
        out["chunks"] = {"KitCopy": out["chunks"]["LabelKit"]}
        out.pop("variables")
        incoming = components("import", bundle=out)
        approval = post(exchange, incoming)["approval"]
        post(exchange, {**incoming, "approval": "invalid"}, 409)
        post(exchange, {**incoming, "approval": approval})
        assert snapshot()["chunks"]["KitCopy"] == "Local"
        theme = {
            "format": 2,
            "templates": {"Paper": "<main>Paper [[*title]] [[*content]]</main>"},
            "themes": {"Paper": "Paper"},
        }
        assert post(
            exchange,
            components("import", bundle={"format": 2, "themes": {"Bad": "Absent"}}),
        )["conflicts"]
        pages = snapshot()["pages"]
        add = components("import", bundle=theme)
        post(exchange, {**add, "approval": post(exchange, add)["approval"]})
        assert snapshot()["themes"]["Paper"] == "Paper" and snapshot()["pages"] == pages
        exported = post(
            exchange, components("export", keys=["themes:Paper", "templates:Paper"])
        )
        assert exported["themes"] == theme["themes"]
        before = snapshot()
        preview = post(exchange, components("preview", name="Paper", id=1))
        assert "<main>Paper " in preview["html"] and snapshot() == before
        post(exchange, components("preview", name="Paper", id=child["id"]), 422)
        switch = components("activate", name="Paper", ids=[1, 2])
        post(exchange, {**switch, "ids": [1, 1]}, 422)
        plan_theme = post(exchange, switch)
        assert len(plan_theme["changes"]) == 2 and snapshot() == before
        post(exchange, {**switch, "ids": [1], "approval": plan_theme["approval"]}, 409)
        post(exchange, {**switch, "approval": plan_theme["approval"]})
        post(exchange, switch, 409)
        assert "<main>Paper " in requests.get(base + "/about", timeout=10).text
        for name in ("Folio", "Orbit", "Grove"):
            kit = json.loads((ROOT / "resources/themes" / (name + ".json")).read_text())
            add = components("import", bundle=kit)
            post(exchange, {**add, "approval": post(exchange, add)["approval"]})
            html = post(exchange, components("preview", name=name, id=1))["html"]
            assert (
                f'data-theme="{name}"' in html
                and "<style>" in html
                and "[[" not in html
            )
        gallery = post(exchange, components("gallery"))
        assert [next(iter(g["themes"])) for g in gallery] == ["Folio", "Orbit", "Grove"]
        editor = login(
            post("action", {"action": "create", "name": "writer", "role": "editor"})[
                "key"
            ]
        )
        for request in [
            components("gallery"),
            components("export", keys=["themes:Paper"]),
            components("preview", name="Paper", id=2),
            components("activate", name="Folio", ids=[1]),
            components("import", bundle=theme),
        ]:
            post(exchange, request, 403, editor)
        for name in ("Orbit", "Grove"):
            move = components("activate", name=name, ids=[1])
            post(exchange, {**move, "approval": post(exchange, move)["approval"]})
    with serve(folder, extra=extra) as base:
        owner = login(password)
        assert 'data-theme="Grove"' in requests.get(base + "/", timeout=10).text
        assert "<main>Paper " in requests.get(base + "/about", timeout=10).text
        assert snapshot()["chunks"]["LabelKit"] == "Local"
        assert not snapshot()["pages"][-1]["published"]
        print("Theme restart and access checks OK")
print("Components OK")
