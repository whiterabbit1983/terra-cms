"""Community workflows on a separate temporary site."""

import atexit
import base64
import os
import re
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

import mailbox_fixture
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
    sink = mailbox_fixture.start(extra)
    extra["TERRA_FORM_NOTIFY"] = "desk@example.test"
    atexit.register(sink.server_close)
    atexit.register(sink.shutdown)
    with serve(folder, extra=extra) as base:
        owner = login(password)

        def post(client, path, status=200, **data):
            r = client.post(base + path, json=data, timeout=10)
            assert r.status_code == status, (path, r.status_code, r.text[:180])
            if status in (200, 201):
                return r.json()

        def account(client):
            text = client.get(base + "/account", timeout=10).text
            client.headers["X-CSRF-TOKEN"] = re.search(
                r'"X-CSRF-TOKEN": "([^"]+)"', text
            )[1]
            return text

        def visitor(name, key):
            client = requests.Session()
            account(client)
            post(client, "/account/login", 204, name=name, password=key)
            account(client)
            return client

        def create(name):
            return post(
                owner, "/admin/visitors", action="create", name=name, groups=[]
            )["key"]

        def read(client):
            return post(client, "/account/profile", action="read")

        key = create("alice")
        alice = visitor("alice", key)
        bob = visitor("bob", create("bob"))
        post(owner, "/account/profile", 401, action="read")

        def update(data, status=200, token=None):
            return post(
                alice,
                "/account/profile",
                status,
                action="save",
                token=read(alice)["token"] if token is None else token,
                profile=data,
            )

        update({"display": "A" * 129}, 422)
        data = {
            "display": "Анна <A>",
            "first": "Анна",
            "last": "Иванова",
            "city": "Тула",
            "bio": "[[Menu]]",
        }
        update(data)
        update(data, 409, "")
        assert read(bob)["profile"]["display"] == ""
        assert read(alice)["profile"]["bio"] == "[[Menu]]"

        def site():
            return owner.get(base + "/admin/site", timeout=10).json()

        def configure(**values):
            snapshot = site()
            snapshot["community"].update(values)
            post(owner, "/admin/site", **snapshot)

        configure(
            fields={
                "birthday": "date",
                "rating": "number",
                "member": "checkbox",
                "city": "text",
            }
        )
        update(dict(data, custom={"birthday": "2025-02-29"}), 422)
        update(dict(data, custom={"rating": "NaN"}), 422)
        update(dict(data, custom={"unknown": "oops"}), 422)
        data["custom"] = {"birthday": "2024-02-29", "rating": "5"}
        update(data)
        assert read(alice)["profile"]["custom"] == data["custom"]
        assert "Сохранить профиль" in account(alice)
        assert "Сохранить профиль" not in account(requests.Session())
        assert "Анна <A>" not in account(alice)
        contact = {"name": "alice", "kind": "visitor", "email": "alice@example.test"}
        post(alice, "/account/recovery", action="bind", password=key, **contact)
        code = mailbox_fixture.code(sink, contact["email"])
        post(bob, "/account/recovery", 403, action="verify", code=code, **contact)
        post(alice, "/account/recovery", action="verify", code=code, **contact)
        assert read(alice)["verified_email"] == contact["email"]
        assert read(bob)["verified_email"] is None
        post(alice, "/account/recovery", 400, action="verify", code=code, **contact)
        configure(signup=["birthday"])
        post(owner, "/admin/registration", action="configure", enabled=True)
        guest = requests.Session()
        assert 'data-field="birthday"' in account(guest)
        post(guest, "/account/register", 422, name="applicant")
        post(
            guest,
            "/account/register",
            422,
            name="applicant",
            fields={"birthday": "2025-02-29"},
        )
        applied = post(
            guest,
            "/account/register",
            201,
            name="applicant",
            fields={"birthday": "2000-03-15"},
        )
        pending = post(owner, "/admin/registration", action="list")["items"][0]
        post(
            owner, "/admin/registration", action="approve", id=pending["id"], groups=[]
        )
        assert (
            read(visitor("applicant", applied["key"]))["profile"]["custom"]["birthday"]
            == "2000-03-15"
        )
        post(owner, "/admin/registration", action="mode", automatic=True)
        time.sleep(5.1)
        auto = post(
            guest,
            "/account/register",
            201,
            name="auto",
            fields={"birthday": "2000-03-15"},
        )
        assert auto["automatic"]
        assert read(visitor("auto", auto["key"]))["name"] == "auto"
        assert not post(owner, "/admin/registration", action="list")["items"]
        post(owner, "/admin/registration", action="mode", automatic=False)
        other = visitor("alice", key)
        sessions = "/account/sessions"
        logins = post(alice, sessions, action="list")
        old = next(v["id"] for v in logins if not v["current"])
        post(bob, sessions, 404, action="revoke", id=old)
        post(alice, sessions, action="revoke", id=old)
        post(other, "/account/profile", 401, action="read")
        other = visitor("alice", key)
        assert len(post(alice, sessions, action="others")) == 1
        post(other, "/account/profile", 401, action="read")
        snapshot = site()
        snapshot["chunks"]["Personal"] = "[[+display]]: [[+custom.rating]] · [[+bio]]"
        snapshot["community"]["sections"] = {"Данные": "Personal"}
        post(owner, "/admin/site", **snapshot)
        assert read(alice)["sections"]["Данные"] == "Анна <A>: 5 · [[Menu]]"
        assert "Анна" not in str(read(bob)["sections"])
        configure(after_login=2, after_logout=1)

        def destination():
            client = requests.Session()
            account(client)
            r = client.post(
                base + "/account/login",
                json={"name": "alice", "password": key},
                timeout=10,
            )
            account(client)
            assert (
                client.post(base + "/account/logout", json={}, timeout=10).headers[
                    "X-Terra-Next"
                ]
                == "/"
            )
            return r.headers.get("X-Terra-Next")

        assert destination() == "/about"
        configure(after_login=5)
        assert destination() is None
        snapshot = site()
        definition = {
            "title": "Booking",
            "message": "Received",
            "enabled": True,
            "fields": [
                {"key": k, "label": k, "kind": k, "required": True}
                for k in ("select", "date", "number", "time")
            ],
        }
        definition["fields"][0]["options"] = ["First", "Second & <more>"]
        snapshot["webforms"] = {"book": definition}
        snapshot["templates"]["Base"] = "[[Form? &name=`book` &async=`1`]]"
        post(owner, "/admin/site", **snapshot)
        intake = requests.Session()

        def receipt():
            raw = intake.get(base + "/", timeout=10).content.decode()
            assert "Second &amp; &lt;more&gt;" in raw
            return dict(re.findall(r'name="(_[a-z]+)" value="([^"]+)"', raw))

        def submit(fields, expected):
            r = intake.post(base + "/account/forms/book", data=fields, timeout=10)
            assert r.status_code == expected, (r.status_code, r.text[:150])

        values = {
            "select": "First",
            "date": "2024-02-29",
            "number": "1.5",
            "time": "17:45",
        }
        entry = receipt() | values
        for k, v in [
            ("select", "Other"),
            ("time", "24:00"),
            ("date", "2025-02-29"),
            ("number", "NaN"),
        ]:
            submit(entry | {k: v}, 422)
        submit(entry, 201)
        address, message = sink.messages.get(timeout=6)
        assert (
            address == "desk@example.test"
            and entry["_receipt"] in message
            and "First" not in message
        )
        definition["fields"].append(
            {
                "key": "extra",
                "label": "Detail",
                "kind": "text",
                "required": True,
                "when": ["select", "First"],
            }
        )

        def save_form():
            snapshot = site()
            snapshot["webforms"]["book"] = definition
            post(owner, "/admin/site", **snapshot)

        save_form()
        submit(entry, 409)
        entry = receipt() | values
        submit(entry, 422)
        submit(entry | {"select": "Second & <more>", "extra": "hidden"}, 422)
        submit(entry | {"extra": "visible"}, 201)
        definition["attachment"] = True
        save_form()
        file = "txt:" + base64.b64encode(b"PRIVATE_FILE").decode()
        entry = receipt() | values | {"extra": "ok", "_attachment": file}
        submit(entry | {"_attachment": "png:YWJj"}, 422)
        submit(entry | {"_attachment": "txt:AA=="}, 422)
        submit(entry, 201)
        inbox = "/admin/inbox"
        req = {"action": "read", "id": entry["_receipt"]}
        post(alice, inbox, 403, **req)
        message = post(owner, inbox, **req)
        assert message["attachment"] == file and "_attachment" not in message["values"]
        post(owner, inbox, action="delete", id=req["id"])
        post(owner, inbox, 404, **req)
        definition["handlers"] = ["trim", "verified", "notice", "audit"]
        save_form()
        submit(receipt() | values | {"extra": "guest"}, 403)
        intake = alice
        entry = receipt() | values | {"extra": "  Private note  "}
        submit(entry, 201)
        submit(entry, 409)
        assert (
            post(owner, inbox, action="read", id=entry["_receipt"])["values"]["extra"]
            == "Private note"
        )
        notices = post(owner, "/admin/notices", action="list")
        assert sum(entry["_receipt"] in n["message"] for n in notices) == 1
        assert "Private note" not in str(notices)
        post(alice, inbox, 403, action="export", offset=0)
        exported = post(owner, inbox, action="export", offset=0, form="book")
        assert any(
            e["values"].get("extra") == "Private note" for e in exported["entries"]
        )
        assert "sender" not in str(exported)
        definition["retention_days"] = 30
        save_form()
        assert site()["webforms"]["book"]["retention_days"] == 30
        # next
        post(owner, "/admin/visitors", action="revoke", name="alice")
        post(alice, "/account/profile", 401, action="read")
        assert not read(visitor("alice", create("alice")))["token"]
print("Community OK")
