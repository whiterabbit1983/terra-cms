"""Staged document changes on a separate temporary site."""

import os
import shutil
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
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


def call(action, status=200, client=None, page=2, **args):
    response = (client or owner).post(
        base + "/admin/editorial",
        json=dict(action=action, page=page, **args),
        timeout=10,
    )
    assert response.status_code == status, (response.status_code, response.text)
    if status == 200:
        return response.json()


def create(name, role):
    r = owner.post(
        base + "/admin/action",
        json={"action": "create", "name": name, "role": role},
        timeout=10,
    )
    return r.json()["key"]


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
        editor_key = create("author", "editor")
        editor = login(editor_key)
        viewer = login(create("reader", "viewer"))

        def desk(client, action, status=200, **payload):
            result = client.post(
                base + "/admin/desk", json={"action": action, **payload}, timeout=10
            )
            assert result.status_code == status, (result.status_code, result.text)
            if status == 200:
                return result.json()

        sample = login(create("prefcheck", "editor"))
        target = [{"tab": "pages", "key": 2}]
        desk(sample, "prefer", attribute="language", choice="en")
        desk(sample, "prefer", 422, attribute="layout", choice="bad")
        desk(sample, "save", tabs=target, group="favorites")
        desk(
            sample,
            "save",
            422,
            tabs=[{"tab": "templates", "key": "Base"}],
            group="favorites",
        )
        desk(sample, "save", 422, tabs=target * 17)
        desk(sample, "save", 403, tabs=target, group="recent")
        desk(sample, "prefer", attribute="recent", choice="on")
        desk(sample, "save", tabs=target, group="recent")
        assert desk(sample, "read") == []
        for group in ("favorites", "recent"):
            assert desk(sample, "read", group=group) == target
            assert desk(viewer, "read", group=group) == []

        def language(client, mode="workspace"):
            html = client.get(base + "/admin?" + mode, timeout=10).text
            return html.split('<html lang="')[1].split('"')[0]

        for mode in ("workspace", "elements", "tree"):
            assert language(sample, mode) == "en"
            assert language(viewer, mode) == "ru"
        owner.post(
            base + "/admin/action",
            json={"action": "revoke", "name": "prefcheck"},
            timeout=10,
        ).raise_for_status()
        replacement = login(create("prefcheck", "editor"))
        assert language(replacement) == "ru"
        assert desk(replacement, "read", group="favorites") == []
        assert desk(replacement, "read", group="recent") == []
        print("Manager preference isolation OK")
        call("read", 403, viewer)
        assert (
            editor.post(
                base + "/admin/action", json={"action": "link_audit"}, timeout=10
            ).status_code
            == 403
        )
        assert (
            editor.post(
                base + "/admin/preflight",
                json=editor.get(base + "/admin/site", timeout=10).json(),
                timeout=10,
            ).status_code
            == 403
        )
        call("read", 404, page=99999)
        before = requests.get(base + "/about", timeout=10).text
        state = call("read", client=editor)
        assert not state["draft"]
        data = {
            "base": state["live"]["base"],
            "title": "Working",
            "content": "Private marker",
        }
        call("save", client=editor, **data)
        call("save", 409, **data)
        assert requests.get(base + "/about", timeout=10).text == before
    rules = {
        **extra,
        "TERRA_REQUIRED_REVIEW": "editor",
        "TERRA_REVIEW_ROLES": '{"publish":["admin"],"discard":["admin"]}',
    }
    with serve(folder, extra=rules) as base:
        owner = login(password)
        editor = login(editor_key)
        assert "publish" not in call("read", client=editor)["allowed"]
        assert call("read", client=editor)["mandatory"]
        current = editor.get(base + "/admin/site", timeout=10).json()
        current["pages"][1]["content"] = "Direct edit"
        for path, payload in [
            ("site", current),
            (
                "resources",
                {
                    "version": current["version"],
                    "action": "save",
                    "page": current["pages"][1],
                },
            ),
            (
                "v1/pages",
                {
                    "version": current["version"],
                    "action": "save",
                    "page": current["pages"][1],
                },
            ),
        ]:
            assert (
                editor.post(
                    base + "/admin/" + path, json=payload, timeout=10
                ).status_code
                == 403
            )
        draft = call("read")["draft"]
        assert draft["content"] == "Private marker" and draft["author"] == "author"
        call("discard", 409, token="old")

        def compete(client):
            payload = data | {
                "action": "save",
                "page": 2,
                "token": draft["token"],
                "content": "Owner" if client is owner else "Editor",
            }
            return client.post(
                base + "/admin/editorial", json=payload, timeout=10
            ).status_code

        with ThreadPoolExecutor(max_workers=2) as pool:
            outcomes = list(pool.map(compete, [owner, editor]))
        assert sorted(outcomes) == [200, 409]
        winner = call("read")["draft"]
        assert winner["content"] == ("Owner" if outcomes[0] == 200 else "Editor")
        call("discard", token=winner["token"])
        assert not call("read")["draft"]
        call("save", client=editor, **data)
        assert requests.get(base + "/about", timeout=10).text == before

        def token():
            return call("read")["draft"]["token"]

        call("assign", 422, token=token(), assignee="reader")
        call("assign", token=token(), assignee="author")
        previous = token()
        call("note", client=editor, token=previous, message="<b>internal only</b>")
        call("note", 409, token=previous, message="old")
        call("save", 422, editor, token=token(), seo={"canonical": "bad"}, **data)
        call(
            "save",
            client=editor,
            token=token(),
            fields={"heading": "draft field"},
            seo={"description": "draft SEO"},
            **data,
        )
        saved = call("read")["draft"]
        assert saved["assignee"] == "author" and saved["notes"][0]["author"] == "author"
        call("publish", 409, token=token())
        call("submit", client=editor, token=token())
        call("approve", 403, editor, token=token())
        call("save", 409, token=token(), **data)
        call("return", token=token())
        call("submit", client=editor, token=token())
        call("approve", token=token())
        assert requests.get(base + "/about", timeout=10).text == before
        call("publish", 403, editor, token=token())
        call("discard", 403, editor, token=token())
        call("publish", token=token())
        assert not call("read")["draft"]
        assert "Private marker" in requests.get(base + "/about", timeout=10).text
        published = call("read")["live"]
        assert (
            published["fields"]["heading"] == "draft field"
            and published["seo"]["description"] == "draft SEO"
        )
        import time

        def prepare(content):
            call(
                "save",
                client=editor,
                base=call("read")["live"]["base"],
                title="Prepared",
                content=content,
            )
            call("submit", client=editor, token=token())
            call("approve", token=token())

        prepare("Queued marker")
        later = int(time.time()) + 500
        call("schedule", 403, editor, token=token(), due=later)
        call("schedule", token=token(), due=later)
        call("publish", 409, token=token())
        call("cancel", token=token())
        call("schedule", token=token(), due=int(time.time()) + 2)
        assert "Private marker" in requests.get(base + "/about", timeout=10).text
    with serve(folder, extra=rules) as base:
        owner = login(password)
        editor = login(editor_key)
        for _ in range(50):
            if not call("read")["draft"]:
                break
            time.sleep(0.2)
        assert "Queued marker" in requests.get(base + "/about", timeout=10).text
        prepare("Must not overwrite")
        call("schedule", token=token(), due=int(time.time()) + 2)
        now = int(time.time())
        pages = base + "/admin/v1/pages"
        item = owner.get(pages + "/2", timeout=10).json()
        item["page"].update(start=now + 1000, end=now + 2000)
        owner.post(
            pages, json=dict(action="save", **item), timeout=10
        ).raise_for_status()
        for _ in range(50):
            if call("read")["date"][1]:
                break
            time.sleep(0.2)
        assert call("read")["date"][1] == 1
        call("cancel", token=token())
        call("discard", token=token())
        assert call(
            "calendar", client=editor, **{"from": now, "until": now + 2000}
        ) == [[now + 1000, 2, "start"]]
        call("calendar", 400, **{"from": now, "until": now + 40 * 86400})
        history = owner.post(
            base + "/admin/action", json={"action": "page_history", "id": 2}, timeout=10
        ).json()
        revision = history[-1]["version"]
        current = call("read")["live"]["base"]
        call("rollback", 403, editor, base=current, revision=revision)
        call("rollback", 404, base=current, revision=-1)
        call("rollback", base=current, revision=revision)
        assert call("read")["draft"]["origin"] == revision
        call("rollback", 409, base=current, revision=revision)
        call("submit", token=token())
        call("approve", client=editor, token=token())
        call("schedule", token=token(), due=int(time.time()) + 2)
        for _ in range(50):
            if not call("read")["draft"]:
                break
            time.sleep(0.2)
        restored = owner.get(pages + "/2", timeout=10).json()["page"]
        assert restored["content"] == state["live"]["content"]
        assert restored["start"] == now + 1000 and restored["end"] == now + 2000
    extra["TERRA_REVIEW_ROUTE"] = "editor,admin"
    with serve(folder, extra=extra) as base:
        owner = login(password)
        editor = login(editor_key)
        reviewer = login(create("reviewer", "editor"))
        prepare_data = {
            "base": call("read")["live"]["base"],
            "title": "Route",
            "content": "Stages",
        }
        call("save", client=editor, **prepare_data)
        call("submit", client=editor, token=token())
        call("approve", 403, token=token())
        call("approve", client=reviewer, token=token())
        call("publish", 409, token=token())
        call("approve", 403, reviewer, token=token())
        call("approve", token=token())
        assert call("read")["draft"]["approvers"] == ["reviewer", "root"]
    extra.pop("TERRA_REVIEW_ROUTE")
    with serve(folder, extra=extra) as base:
        owner = login(password)
        call("publish", 409, token=token())
        call("return", token=token())
        assert not call("read")["draft"]["approvers"]
        editor = login(editor_key)

        def notice(client, action, status=200, **args):
            r = client.post(
                base + "/admin/notices", json={"action": action, **args}, timeout=10
            )
            assert r.status_code == status, r.text
            if status == 200:
                return r.json()

        notice(editor, "send", 403, recipient="root", message="test")
        notice(owner, "send", recipient="author", message="<em>message</em>")
        inbox = notice(editor, "list")
        item = next(n for n in inbox if not n["page"])
        events = {n["message"] for n in inbox if n["page"] == 2}
        assert {
            "Изменён ответственный",
            "Материал согласован",
            "Материал опубликован",
            "Отложенная публикация заблокирована",
        } <= events
        assert item["message"] == "<em>message</em>" and not item["seen"]
        assert not notice(owner, "read", id=item["id"])
        assert notice(editor, "read", id=item["id"])
        assert next(n for n in notice(editor, "list") if n["id"] == item["id"])["seen"]

        def team(client, op, status=200):
            r = client.post(
                base + "/admin/team", json={"action": op, "page": 2}, timeout=10
            )
            assert r.status_code == status, r.text
            if status == 200:
                return r.json()

        assert team(editor, "lock")["lease"]["mine"]
        assert not team(owner, "status")["lease"]["mine"]
        team(owner, "lock", 423)
        call("discard", 423, token=token())
        record = owner.get(base + "/admin/v1/pages/2", timeout=10).json()
        record["page"]["content"] = "Locked"
        assert (
            owner.post(
                base + "/admin/v1/pages", json={"action": "save", **record}, timeout=10
            ).status_code
            == 423
        )
        assert team(owner, "unlock")["lease"] is None
        team(owner, "lock")
        team(editor, "unlock", 423)
        team(owner, "unlock")
        assert team(editor, "present")["editors"] == []
        assert team(owner, "present")["editors"] == ["author"]
        assert team(editor, "status")["editors"] == ["root"]
    print("Editorial workflow OK")
