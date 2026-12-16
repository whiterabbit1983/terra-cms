"""Community workflows on a separate temporary site."""

import os
import re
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
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    password = (folder / "storage/admin.key").read_text().strip()
    extra = {}
    if url := os.environ.get("TERRA_TEST_DATABASE_URL"):
        extra["TERRA_DATABASE_URL"] = url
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

        alice = visitor("alice", create("alice"))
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
        # next
        post(owner, "/admin/visitors", action="revoke", name="alice")
        post(alice, "/account/profile", 401, action="read")
        assert not read(visitor("alice", create("alice")))["token"]
print("Community OK")
