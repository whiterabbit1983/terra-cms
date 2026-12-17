"""Check prices, idempotency, multi-line atomic stock changes and restart isolation."""

import atexit
import json
import os
import secrets
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import checkout_fixture
import gallery_fixture
import mailbox_fixture
import order_load
import requests
import restore_shop
from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    folder = Path(tmp)
    if "--packaged" in sys.argv:
        exe = folder / "terra"
        shutil.copy2(ROOT / "target/release/terra-cms", exe)

    def cli(*args, ok=True):
        result = subprocess.run(
            [exe, *args, "--json"],
            cwd=folder,
            env={"PATH": ""},
            timeout=40,
            capture_output=True,
            text=True,
            check=False,
        )
        assert (result.returncode == 0) == ok, (args, result.stdout, result.stderr)
        if ok:
            return json.loads(result.stdout)["data"]

    cli("new", "shop", "--starter", "catalog")
    key = cli("release", "keygen", "--key", "key")["verify_key"]
    auth = {}
    users = []
    for role in ["reader", "agent", "owner"]:
        pin = cli("release", "credential", "--output", role + ".key")
        users.append(dict(name=role, role=role, **pin))
        auth[role] = {
            "Authorization": "Bearer " + (folder / (role + ".key")).read_text()
        }
    url = os.getenv(
        "TERRA_TEST_DATABASE_URL", f"sqlite://{folder}/shop.sqlite?mode=rwc"
    )
    stock = folder / "shop/inventory.json"
    products = [
        {"sku": "a", "title": "Tea", "price_minor": 1200, "initial_stock": 4},
        {"sku": "b", "title": "Milk", "price_minor": 500, "initial_stock": 1},
    ]

    def inventory(items):
        stock.write_text(json.dumps({"currency": "RUB", "items": items}))

    inventory(products * 2)
    cli("validate", "--directory", "shop", ok=False)
    inventory(products)
    common = ["build", "--directory", "shop", "--site", "shop", "--key", "key"]
    cli(*common, "--sequence", "1", "--output", "bad", ok=False)
    if "--browser" in sys.argv:
        preview = subprocess.Popen(
            [exe, "dev", "--directory", "shop", "--port", "0"],
            cwd=folder,
            stderr=subprocess.PIPE,
            text=True,
            env={"PATH": ""},
        )
        try:
            base = preview.stderr.readline().split()[-1].rstrip("/")
            subprocess.run(
                ["node", ROOT / "tests/commerce.mjs", base, "preview"],
                timeout=30,
                check=True,
            )
        finally:
            preview.terminate()
            preview.wait(timeout=10)
    (folder / "shop/accounts.json").write_text('{"registration":"invite"}')
    model = {
        "fields": {
            "title": {"kind": "text", "required": True},
            "slots": {"kind": "integer"},
            "internal": {"kind": "text"},
        },
        "view": [{"field": "title", "tag": "h3"}, {"field": "slots", "tag": "p"}],
    }
    (folder / "shop/runtime.json").write_text(
        json.dumps(
            {
                "uploads": True,
                "gallery": True,
                "mail": True,
                "stripe": "--packaged" not in sys.argv,
                "refunds": "--packaged" not in sys.argv,
                "models": {"events": model, "notes": {"fields": model["fields"]}},
            }
        )
    )
    with (folder / "shop/templates/Base.html").open("a") as template:
        template.write("[[Gallery]][[Comments]][[Records? &model=`events`]]")
    stripe = None
    pay_env = {}
    if "--packaged" not in sys.argv:
        stripe, pay_env = checkout_fixture.start()
    smtp_env = {}
    sink = mailbox_fixture.start(smtp_env)
    atexit.register(sink.server_close)
    atexit.register(sink.shutdown)
    for version in [1, 2]:
        if version == 2:
            if stripe:
                pay_env["TERRA_RECONCILE_SECONDS"] = "300"
                pay_env.pop("TERRA_ALLOW_REFUNDS")
            products[0].update(price_minor=1500, initial_stock=100)
            inventory(products)
        cli(
            *common,
            "--sequence",
            str(version),
            "--profile",
            "operator",
            "--output",
            f"app{version}",
        )
        runtime_env = {
            **smtp_env,
            **pay_env,
            "TERRA_VERIFY_KEY": key,
            "TERRA_SITE_ID": "shop",
            "TERRA_OFFICE_USERS": json.dumps(users),
            "TERRA_STATE_URL": url,
            "TERRA_PORT": "0",
        }
        proc = subprocess.Popen(
            [folder / f"app{version}"],
            cwd=folder,
            stderr=subprocess.PIPE,
            text=True,
            env=runtime_env,
        )
        try:
            line = proc.stderr.readline()
            assert "http://127.0.0.1:" in line, line
            addr = line.split()[-1]

            def get(path, role=None, addr=addr):
                r = requests.get(addr + path, headers=auth.get(role), timeout=10)
                assert r.ok, r.text
                return r.json()

            def post(path, data, role=None, addr=addr):
                return requests.post(
                    addr + path, headers=auth.get(role), json=data, timeout=10
                )

            def available():
                return [p["quantity"] for p in get("/office/stock", "reader")["items"]]

            catalog = get("/api/catalog")
            assert "quantity" not in catalog["items"][0]
            if version == 1:
                assert post("/office/invitations", {}, "agent").status_code == 403
                for visitor in ["alice", "bob"]:
                    invite = post("/office/invitations", {}, "owner").json()[
                        "invitation"
                    ]
                    profile = {"display": visitor, "invitation": invite}
                    registration = post("/api/member/register", profile)
                    assert registration.status_code == 201, registration.text
                    if visitor == "alice":
                        alice_key = registration.json()["key"]
                    assert post("/api/member/register", profile).status_code == 403
                    login = post(
                        "/api/member/login", {"key": registration.json()["key"]}
                    )
                    assert login.status_code == 204, login.text
                    cookie = login.headers["set-cookie"]
                    assert all(
                        k in cookie
                        for k in [
                            "Secure",
                            "HttpOnly",
                            "SameSite=Strict",
                            "Max-Age=3600",
                        ]
                    )
                    auth[visitor] = {"Cookie": cookie.split(";")[0]}
                    assert get("/api/member", visitor)["display"] == visitor
                assert (
                    'data-terra-discussion="1"'
                    in requests.get(addr + "/", timeout=5).text
                )
                account_key = registration.json()["key"]
                old = {"key": account_key}
                users_view = get("/office/members", "owner")
                assert len(users_view) == 2
                assert not any(
                    set(u) & {"secret", "key", "email", "digest"} for u in users_view
                )
                assert (
                    requests.get(
                        addr + "/office/members", headers=auth["agent"], timeout=5
                    ).status_code
                    == 403
                )
                bob = next(u for u in users_view if u["display"] == "bob")
                directory = "/office/members/" + bob["id"]
                assert bob["sessions"] == 1 and not bob["disabled"]
                suspend = {"version": 0, "action": "suspend"}
                assert post(directory, suspend, "agent").status_code == 403
                assert post(directory, suspend, "owner").status_code == 204
                assert post(directory, suspend, "owner").status_code == 409
                assert (
                    requests.get(
                        addr + "/api/member", headers=auth["bob"], timeout=5
                    ).status_code
                    == 401
                )
                assert post("/api/member/login", old).status_code == 401
                assert (
                    post(
                        directory, {"version": 1, "action": "enable"}, "owner"
                    ).status_code
                    == 204
                )
                assert (
                    requests.get(
                        addr + "/api/member", headers=auth["bob"], timeout=5
                    ).status_code
                    == 401
                )
                assert post("/api/member/login", old).status_code == 204
                assert (
                    post(
                        directory, {"version": 2, "action": "revoke"}, "owner"
                    ).status_code
                    == 204
                )
                login = post("/api/member/login", old)
                auth["bob"] = {"Cookie": login.headers["set-cookie"].split(";")[0]}
                assert [e["action"] for e in get(directory + "/events", "owner")] == [
                    "revoke",
                    "enable",
                    "suspend",
                ]
                assert post("/api/member/rotate", old, "alice").status_code == 401
                extra_login = post("/api/member/login", old)
                sibling = {"Cookie": extra_login.headers["set-cookie"].split(";")[0]}
                assert post("/api/member/logout-all", old, "bob").status_code == 204
                assert (
                    requests.get(
                        addr + "/api/member", headers=sibling, timeout=5
                    ).status_code
                    == 401
                )
                assert post("/api/member/rotate", old, "bob").status_code == 401
                login = post("/api/member/login", old)
                auth["bob"] = {"Cookie": login.headers["set-cookie"].split(";")[0]}
                rotated = post("/api/member/rotate", old, "bob")
                assert rotated.status_code == 200
                assert post("/api/member/login", old).status_code == 401
                account_key = rotated.json()["key"]
                login = post("/api/member/login", rotated.json())
                auth["bob"] = {"Cookie": login.headers["set-cookie"].split(";")[0]}

                mail = "/api/member/mail/"
                email = "reader@example.test"
                verify = {"key": account_key, "email": email}
                assert post(mail + "verify", verify, "alice").status_code == 401
                assert post(mail + "verify", verify, "bob").status_code == 202
                proof = {"code": mailbox_fixture.code(sink, email)}
                assert post(mail + "confirm", proof, "alice").status_code == 403
                assert post(mail + "confirm", proof, "bob").status_code == 204
                assert post(mail + "confirm", proof, "bob").status_code == 403
                record_url = "/office/records/events"
                record = {
                    "version": 0,
                    "published": False,
                    "fields": {
                        "title": "<b>Event</b>",
                        "internal": "Private text",
                        "slots": 3,
                    },
                }
                assert post(record_url, record, "reader").status_code == 403
                assert (
                    post(
                        record_url, {**record, "fields": {"slots": "3"}}, "agent"
                    ).status_code
                    == 422
                )
                assert (
                    post(
                        record_url,
                        {**record, "fields": {"title": "test", "extra": 42}},
                        "agent",
                    ).status_code
                    == 422
                )
                saved = post(record_url, record, "agent").json()
                assert get("/api/records/events")["items"] == []
                assert (
                    requests.get(addr + "/api/records/notes", timeout=5).status_code
                    == 404
                )
                update = {**record, **saved, "published": True}
                assert post(record_url, update, "agent").ok
                assert post(record_url, update, "agent").status_code == 409
                discussion = "/api/comments/1"
                body = "<img src=x onerror=alert(1)> [[!raw]]"
                assert post(discussion, {"body": body}).status_code == 401
                assert (
                    post("/api/comments/9999", {"body": body}, "alice").status_code
                    == 404
                )
                made = post(discussion, {"body": body}, "alice")
                assert made.status_code == 202, made.text
                assert get(discussion) == []
                comment = "/office/comments/" + made.json()["id"]
                review = {"version": 1, "status": "published"}
                assert post(comment, review, "reader").status_code == 403
                assert post(comment, review, "agent").status_code == 204
                assert post(comment, review, "agent").status_code == 409
                assert get(discussion)[0]["body"] == body
                gallery = gallery_fixture.submit(addr, auth, get, post)
                files = "/api/member/files"
                payload = b"<script>bad()</script>"

                def upload(filename, data, base=addr, route=files):
                    return requests.post(
                        base + route,
                        data=data,
                        headers={**auth["alice"], "X-File-Name": filename},
                        timeout=5,
                    )

                assert upload("../private", payload).status_code == 422
                assert upload("x", b"x" * 262145).status_code == 413
                file = upload("document.html", payload)
                assert file.status_code == 201, file.text
                url_file = files + "/" + file.json()["id"]
                assert get(files, "bob") == []
                assert (
                    requests.get(
                        addr + url_file, headers=auth["bob"], timeout=5
                    ).status_code
                    == 404
                )
                assert (
                    requests.delete(
                        addr + url_file, headers=auth["bob"], timeout=5
                    ).status_code
                    == 404
                )
                cart = {
                    "request_key": secrets.token_hex(16),
                    "contact": "person",
                    "items": {"a": 2, "b": 2},
                    "version": catalog["version"],
                }
                assert post("/api/orders", dict(cart, price_minor=1)).status_code == 422
                first = post("/api/orders", cart, "alice")
                assert first.status_code == 201
                assert first.json()["quote"]["total_minor"] == 3400
                assert post("/api/orders", cart, "alice").json() == first.json()
                assert post("/api/orders", cart, "bob").status_code == 409
                assert post("/api/orders", cart).status_code == 409
                assert get("/api/member", "bob")["orders"] == []
                assert (
                    post("/api/orders", dict(cart, contact="other")).status_code == 409
                )
                path = "/office/orders/" + first.json()["id"]
                decision = {"status": "accepted"}
                assert post(path, decision, "reader").status_code == 403
                assert post(path, decision, "agent").status_code == 409
                assert available() == [4, 1]
                assert get("/office/orders", "reader")[0]["status"] == "pending"
                update = {"version": 1, "quantity": 3}
                for role, code in [("agent", 403), ("owner", 204), ("owner", 409)]:
                    assert post("/office/stock/b", update, role).status_code == code
                with ThreadPoolExecutor(max_workers=2) as pool:
                    codes = list(
                        pool.map(
                            lambda _, path=path, decision=decision: (
                                post(path, decision, "agent").status_code
                            ),
                            range(2),
                        )
                    )
                assert sorted(codes) == [204, 409]
                if stripe:
                    checkout_fixture.exercise(
                        stripe, pay_env, addr, first.json()["id"], post, get
                    )
            else:
                assert (
                    post(
                        mail + "recover", {"email": "unknown@example.test"}
                    ).status_code
                    == 202
                )
                assert post(mail + "recover", {"email": email}).status_code == 202
                code = {"code": mailbox_fixture.code(sink, email)}
                reset = post(mail + "reset", code)
                assert reset.ok, reset.text
                assert post(mail + "reset", code).status_code == 403
                assert (
                    requests.get(
                        addr + "/api/member", headers=auth["bob"], timeout=5
                    ).status_code
                    == 401
                )
                assert (
                    post("/api/member/login", {"key": account_key}).status_code == 401
                )
                login = post("/api/member/login", reset.json())
                assert login.status_code == 204
                auth["bob"] = {"Cookie": login.headers["set-cookie"].split(";")[0]}
                assert catalog["items"][0]["price_minor"] == 1500
                assert post("/api/orders", cart).status_code == 409
                orders = get("/office/orders", "agent")
                assert (
                    len(orders) == 1
                    and orders[0]["status"] == "accepted"
                    and orders[0]["actor"] == "agent"
                )
                assert orders[0]["quote"]["total_minor"] == 3400
                if stripe:
                    assert not get("/office/orders", "owner")[0]["cancellable"]
                    assert (
                        post(
                            path,
                            {
                                "status": "cancelled",
                                "confirm_order": first.json()["id"],
                            },
                            "owner",
                        ).status_code
                        == 409
                    )
                assert get(discussion)[0]["display"] == "alice"
                assert (
                    post(
                        comment, {"version": 2, "status": "hidden"}, "owner"
                    ).status_code
                    == 204
                )
                assert get(discussion) == []
                gallery_fixture.remove(addr, auth, post, gallery)
                download = requests.get(
                    addr + url_file, headers=auth["alice"], timeout=5
                )
                assert (
                    download.content == payload
                    and "attachment" in download.headers["Content-Disposition"]
                )
                assert download.headers["Content-Type"] == "application/octet-stream"
                assert (
                    requests.delete(
                        addr + url_file, headers=auth["alice"], timeout=5
                    ).status_code
                    == 204
                )
                assert get(files, "alice") == []
                feed = get("/api/records/events")
                assert feed == {"tags": ["h3", "p"], "items": [["<b>Event</b>", 3]]}
                assert (
                    get(record_url, "reader")[0]["fields"]["internal"] == "Private text"
                )
                assert len(get(directory + "/events", "owner")) == 3
                mine = get("/api/member", "alice")["orders"]
                assert mine[0]["paid"] == (stripe is not None)
                if stripe:
                    checkout_fixture.scheduled(get)
                    assert (
                        post(
                            "/office/payments/" + mine[0]["id"] + "/refund", {}, "owner"
                        ).status_code
                        == 405  # only the public GET fallback remains
                    )
                assert (
                    len(mine) == 1
                    and mine[0]["status"] == "accepted"
                    and "actor" not in mine[0]
                )
                assert get("/api/member", "bob")["orders"] == []
                assert post("/api/member/logout", {}, "alice").status_code == 204
                assert (
                    requests.get(
                        addr + "/api/member", headers=auth["alice"], timeout=5
                    ).status_code
                    == 401
                )
            if version == 1:
                if sys.platform == "linux":
                    restore_shop.schedule(exe, folder, url)
                expected = {
                    (route, role): get(route, role)
                    for route, role in [
                        ("/api/member", "alice"),
                        ("/api/catalog", None),
                        ("/office/orders", "owner"),
                        ("/office/stock", "owner"),
                        (directory + "/events", "owner"),
                        (record_url, "agent"),
                        ("/api/records/events", None),
                        (discussion, None),
                        ("/api/gallery", None),
                        (files, "alice"),
                    ]
                }
            assert available() == [2, 1]
            assert requests.get(addr + "/shop", timeout=5).ok
            if version == 2:
                extra_cart = dict(
                    cart,
                    items={"a": 1, "b": 1},
                    request_key=secrets.token_hex(16),
                    version=catalog["version"],
                )
                extra_id = post("/api/orders", extra_cart).json()["id"]
                route = "/office/orders/" + extra_id
                assert post(route, decision, "agent").status_code == 204
                assert available() == [1, 0]
                cancel = {"status": "cancelled", "confirm_order": extra_id}
                assert post(route, cancel, "agent").status_code == 403
                assert post(route, {"status": "cancelled"}, "owner").status_code == 409
                with ThreadPoolExecutor(max_workers=2) as pool:
                    results = list(
                        pool.map(
                            lambda _, route=route, cancel=cancel: (
                                post(route, cancel, "owner").status_code
                            ),
                            range(2),
                        )
                    )
                assert sorted(results) == [204, 409]
                assert available() == [2, 1]
                history = get(route, "reader")
                assert [e["status"] for e in history] == [
                    "pending",
                    "accepted",
                    "cancelled",
                ]
                assert [e["actor"] for e in history[1:]] == ["agent", "owner"]
                assert (
                    get("/office/orders?status=cancelled", "owner")[0]["id"] == extra_id
                )
            if version == 2 and "--browser" in sys.argv:
                subprocess.run(
                    [
                        "node",
                        ROOT / "tests/commerce.mjs",
                        addr,
                        "operator" if stripe else "packaged",
                    ],
                    input=(folder / "owner.key").read_text(),
                    text=True,
                    timeout=30,
                    check=True,
                )
            if version == 2 and (
                "--load" in sys.argv or "TERRA_TEST_DATABASE_URL" in os.environ
            ):
                order_load.exercise(
                    addr, auth["reader"], 1000 if "--load" in sys.argv else 205
                )
        finally:
            proc.terminate()
            proc.wait(timeout=10)
        if version == 1:
            trial_url = (
                f"sqlite://{folder}/drill.sqlite"
                if url.startswith("sqlite:")
                else os.environ["TERRA_TEST_DRILL_URL"]
            )
            restore_shop.rehearse(
                exe,
                folder,
                folder / "app1",
                runtime_env,
                trial_url,
                auth,
                alice_key,
                expected,
                (url_file, payload),
                gallery,
            )
    if url.startswith("sqlite:"):
        import sqlite3

        cli(
            "release",
            "snapshot",
            "--database",
            "shop.sqlite",
            "--output",
            "clean.sqlite",
            "--site",
            "shop",
            "--confirm",
            "--stopped",
        )
        extra = int("--browser" in sys.argv)
        with sqlite3.connect(folder / "clean.sqlite") as db:
            assert db.execute(
                "SELECT COUNT(*) FROM terra_member_sessions"
            ).fetchone() == (0,)
            assert db.execute("SELECT COUNT(*) FROM terra_members").fetchone() == (
                2 + extra,
            )
            assert db.execute(
                "SELECT COUNT(*) FROM terra_member_orders"
            ).fetchone() == (1 + extra,)
        with sqlite3.connect(folder / "shop.sqlite") as db:
            assert db.execute(
                "SELECT COUNT(*) FROM terra_member_sessions"
            ).fetchone() == (1,)
print(
    "Signed products, private order histories, revocation and concurrent order decisions OK"
)
