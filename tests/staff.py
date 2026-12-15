"""Staff administration on a separate temporary site."""

import os
import shutil
import subprocess
import tempfile
import time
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

        def post(action, status=200, client=None, route="staff", **args):
            r = (client or owner).post(
                base + "/admin/" + route, json={"action": action, **args}, timeout=10
            )
            assert r.status_code == status, (action, r.status_code, r.text[:160])
            if status == 200:
                return r.json()

        def create(name, role="editor"):
            return post("create", route="action", name=name, role=role)["key"]

        key = create("writer")
        writer = login(key)
        viewer = login(create("reader", "viewer"))
        profile = {"display": "A", "department": "Editorial", "bio": "<test>"}
        post("read", 403, client=viewer, owner="writer")
        post("save", client=writer, token="", profile=profile)
        post("save", 409, client=writer, token="", profile=profile)
        state = post("read", owner="writer")
        assert state["profile"]["display"] == "A"
        post(
            "save",
            422,
            client=writer,
            token=state["token"],
            profile={"display": "x" * 129},
        )
        profile.update(first="Ada", last="Example", title="Author")
        post(
            "save",
            422,
            client=writer,
            token=state["token"],
            profile={**profile, "avatar": 99999},
        )
        image = post(
            "upload",
            route="action",
            name="dot.png",
            data="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYGAAAAAEAAH2FzhVAAAAAElFTkSuQmCC",
        )
        profile["avatar"] = image
        post("save", client=writer, token=state["token"], profile=profile)
        assert post("read", owner="writer")["profile"] == profile

        def directory(op="list", status=200, client=None, **args):
            if op != "list" and "token" not in args:
                args["token"] = directory()["token"]
            return post("directory", status, client, command={"op": op, **args})

        directory(status=403, client=writer)
        old = directory()["token"]
        directory("create", path="News")
        directory("create", 409, path="News/Local", token=old)
        directory("create", path="News/Local")
        directory("assign", owner="writer", path="News/Local")
        directory("remove", 409, path="News/Local")
        directory("remove", 409, path="News")
        assert directory()["members"]["writer"][1] == "News/Local"
        directory("policy", 422, path="News", deny=["typo"])
        directory("policy", path="News", deny=["editorial", "upload"])
        post("read", 403, writer, "editorial", page=1)
        post("upload", 403, writer, "action", name="dot.png", data="broken")
        directory("policy", path="News", deny=[])
        post("read", 200, writer, "editorial", page=1)
        directory(
            "personal", owner="writer", deny=["media", "drafts", "team", "direct"]
        )
        post("media", 403, writer, "action")
        post("folders", 403, writer, "media")
        post("list", 403, writer, "drafts")
        post("status", 403, writer, "team", page=1)
        directory("personal", owner="writer", deny=[])
        post("media", 200, writer, "action")
        directory("policy", path="News", deny=["drafts"])
        matrix = directory()["rights"]
        assert not matrix["reader"]["allowed"]["direct"]
        assert "drafts" in matrix["writer"]["inherited"]
        assert not matrix["writer"]["allowed"]["drafts"]
        assert matrix["writer"]["allowed"]["editorial"]
        post("inspect", 403, writer, role="admin", page=1)
        assert not post("inspect", role="viewer", page=1)["edit"]
        assert post("inspect", role="editor", page=1)["publish"]
        post("inspect", 422, role="missing", page=1)
        post("inspect", 404, role="admin", page=99999)

        def setting(field, status=200, who="writer", **params):
            return directory("set", status, owner=who, patch={"field": field, **params})

        directory("personal", owner="writer", deny=["media", "drafts"])
        setting("temporary", 422, gate="drafts", until=int(time.time()) + 600)
        setting("temporary", gate="media", until=int(time.time()) + 2)
        post("media", 200, writer, "action")
        time.sleep(2.1)
        post("media", 403, writer, "action")
        directory("personal", owner="writer", deny=[])
        setting("block", blocked=True)
        post("read", 401, writer)
        login(key, 401)
        setting("block", blocked=False)
        post("read", 401, writer)
        writer = login(key)
        assert post("read", client=writer)["profile"]["avatar"] == image
        setting("block", 404, who="root", blocked=True)
        setting("limit", 422, sessions=17)
        setting("limit", sessions=1)
        second = login(key)
        post("read", 401, writer)
        post("read", client=second)
        setting("limit", sessions=0)
        writer = login(key)
        post("read", client=second)
        setting("limit", sessions=1)
        writer = login(key)
        post("read", 401, second)
        post("history", 403, writer)
        history = post("history")
        assert history[0][3] == "staff.limit" and '"sessions":1' in history[0][4]
        assert post("history", before=history[0][0]) == history[1:]
        assert key not in str(history)
        setting("review", 422, roles=["viewer"])
        setting("review", roles=["editor", "admin"])

        def work():
            return post("read", client=writer, route="editorial", page=1)

        def act(action, client=None, status=200, **args):
            draft = work()["draft"] or {}
            return post(
                action,
                status,
                client,
                "editorial",
                page=1,
                token=draft.get("token", ""),
                **args,
            )

        act("save", writer, base=work()["live"]["base"], title="Review", content="Text")
        act("submit")
        assert work()["draft"]["route"] == ["editor", "admin"]
        act("approve", status=403)
        act("approve", writer, 403)
        reviewer = login(create("reviewer"))
        act("approve", reviewer)
        act("approve")
        setting("review", roles=["admin"])
        assert work()["changed_route"]
        act("publish", status=409)
        act("return")
        act("assign", assignee="writer")
        end = int(time.time()) + 600
        setting("cover", 422, substitute="reader", until=end)
        setting("cover", substitute="reviewer", until=end)
        assert work()["cover"] == "reviewer"
        act("note", message="Cover")
        assert any(
            n["page"] == 1 for n in post("list", client=reviewer, route="notices")
        )
        directory("personal", owner="reviewer", deny=["editorial"])
        assert work()["cover"] is None
        assert not post("list", client=reviewer, route="notices")
        directory("personal", owner="reviewer", deny=[])
        setting("cover", substitute="", until=0)
        assert work()["cover"] is None
        post("activity", 403, writer)
        report = post("activity")
        assert report["total"] == 1 and report["tasks"][0]["assignee"] == "writer"
        assert any(a[0] == "writer" for a in report["online"])
        assert any(a[:2] == ["root", "editorial.note"] for a in report["recent"])
        assert "content" not in report["tasks"][0]
        directory("personal", owner="writer", deny=["direct"])
        original = writer.get(base + "/admin/site", timeout=10).json()
        original["pages"][0]["title"] = "Disallowed"
        assert (
            writer.post(base + "/admin/site", json=original, timeout=10).status_code
            == 403
        )
        setting("cover", substitute="reviewer", until=end)
        setting("block", blocked=True)
    with serve(
        folder,
        extra={**extra, "TERRA_SCHEMA_MODE": "check", "TERRA_REVIEW_ROUTE": "editor"},
    ) as base:
        owner = login(password)
        login(key, 401)
        assert directory()["members"]["writer"][2]["blocked"]
        setting("block", blocked=False)
        writer = login(key)
        assert work()["cover"] == "reviewer"
        assert post("read", client=writer)["profile"]["first"] == "Ada"
        act("submit", writer)
        assert work()["draft"]["route"] == ["editor", "admin"]
        act("approve", login(create("secondreviewer")))
        act("approve")
        act("publish")
        assert work()["live"]["title"] == "Review"
        post("revoke", route="action", name="writer")
        writer = login(create("writer"))
        assert not post("read", client=writer)["profile"]["display"]
        data = directory()
        assert "writer" not in data["cover"]
        assert data["members"]["writer"][1] == ""
        assert not data["members"]["writer"][2]["deny"]
        second_owner = login(password)
        token = data["token"]

        def competing_change(session, gate):
            command = {
                "op": "personal",
                "token": token,
                "owner": "writer",
                "deny": [gate],
            }
            return session.post(
                base + "/admin/staff",
                json={"action": "directory", "command": command},
                timeout=10,
            ).status_code

        with ThreadPoolExecutor(max_workers=2) as pool:
            outcomes = list(
                pool.map(competing_change, [owner, second_owner], ["team", "media"])
            )
        assert sorted(outcomes) == [200, 409], outcomes
        winner = ["team", "media"][outcomes.index(200)]
        assert directory()["members"]["writer"][2]["deny"] == [winner]
        print("Competing staff updates OK")
        print("Staff restart, route composition and account cleanup OK")
print("Staff OK")
