"""Build, verify and run a sealed application with no development environment."""

import json
import os
import re
import secrets
import socket
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)

    def run(*args, ok=True):
        p = subprocess.run(
            [exe, *args, "--json"],
            env={"HOME": tmp},
            cwd=root,
            text=True,
            capture_output=True,
            check=False,
            timeout=45,
        )
        assert (p.returncode == 0) == ok, (args, p.stdout, p.stderr)
        if ok:
            return json.loads(p.stdout)["data"]
        return p.stdout + p.stderr

    key = run("release", "keygen", "--key", "key")["verify_key"]
    run("new", "project", "--starter", "business")
    project = root / "project"
    (project / "assets").mkdir()
    (project / "assets/style.css").write_text("p{color:red}")
    long_css = "p{color:red}\n" * 1024
    (project / "assets/long.css").write_text(long_css)
    (project / "pages/secret.md").write_text(
        '---\n{"id":42,"parent":1,"slug":"draft","title":"Draft","template":"Base","fields":{},"published":false,"menu":false}\n---\nsecret-draft-42'
    )

    def build(name, sequence=1, profile="strict", ok=True):
        return run(
            "build",
            "--directory",
            "project",
            "--site",
            "company",
            "--sequence",
            str(sequence),
            "--profile",
            profile,
            "--key",
            "key",
            "--output",
            name,
            ok=ok,
        )

    app = build("app")
    assert app == build("copy")
    verify = ["--site", "company", "--verify-key", key]
    assert run("release", "verify", "--app", "app", *verify) == app
    run(
        "release",
        "verify",
        "--app",
        "app",
        "--site",
        "wrong",
        "--verify-key",
        key,
        ok=False,
    )
    altered = bytearray((root / "copy").read_bytes())
    for i in [512, -90, -50, -1]:
        tamper = altered.copy()
        tamper[i] ^= 1
        (root / "bad").write_bytes(tamper)
        run("release", "verify", "--app", "bad", *verify, ok=False)

    def serve(name, **env):
        return subprocess.Popen(
            [root / name],
            cwd=root,
            env={
                "TERRA_SITE_ID": "company",
                "TERRA_VERIFY_KEY": key,
                "TERRA_PORT": "0",
                "APP_ENV": "development",
                **env,
            },
            stderr=subprocess.PIPE,
            text=True,
        )

    proc = serve("app")
    try:
        addr = proc.stderr.readline().strip().split()[-1]
        assert addr.startswith("http://127.0.0.1:"), addr

        def get(path):
            return requests.get(addr + path, timeout=5)

        assert get("/healthz").status_code == 204
        for path in ["/", "/services", "/contact", "/about"]:
            page = get(path)
            assert page.ok and "secret-draft-42" not in page.text
            assert "frame-ancestors 'none'" in page.headers["Content-Security-Policy"]
        assert get("/assets/style.css").text == "p{color:red}"

        def variant(encoding, etag=None):
            headers = {"Accept-Encoding": encoding}
            if etag:
                headers["If-None-Match"] = etag
            return requests.get(addr + "/assets/long.css", timeout=5, headers=headers)

        plain = variant("identity")
        zipped = variant("br, gzip")
        assert zipped.headers["Content-Encoding"] == "gzip"
        assert zipped.headers["Vary"] == "Accept-Encoding"
        assert int(zipped.headers["Content-Length"]) < len(long_css) // 4
        assert plain.text == zipped.text == long_css
        identity = plain.headers["ETag"]
        compressed = zipped.headers["ETag"]
        assert compressed != identity
        assert variant("gzip", identity).status_code == 200
        cached = variant("gzip", f'"other", W/{compressed}')
        assert cached.status_code == 304 and not cached.content
        assert (
            cached.headers["ETag"] == compressed
            and cached.headers["Vary"] == "Accept-Encoding"
        )
        assert variant("*;q=1, gzip;q=0").headers["ETag"] == identity
        assert variant("gzip;q=0.25, identity;q=0.5").headers["ETag"] == identity
        assert variant("gzip;q=0, identity;q=0").status_code == 406
        assert variant("gzip;q=invalid").headers["ETag"] == identity
        assert (
            requests.head(
                addr + "/assets/long.css",
                headers={"Accept-Encoding": "gzip"},
                timeout=5,
            ).headers["ETag"]
            == compressed
        )
        for path in [
            "/office",
            "/admin",
            "/account",
            "/admin/v1/pages",
            "/_terra/page/42",
            "/draft",
            "/site.json",
            "/.env",
            "/key",
        ]:
            assert get(path).status_code == 404, path
        assert requests.post(addr + "/", timeout=5).status_code == 405
    finally:
        proc.terminate()
        proc.wait(timeout=10)
    print(
        "Signed deterministic build, prefix/payload verification and isolated HTTP routes OK"
    )
    dest = root / "install"
    dest.mkdir(mode=0o750)
    deploy_args = ["--directory", str(dest), *verify]

    def plan(name):
        return run("release", "plan", "--app", name, *deploy_args)

    def activate(name, review, op="activate", ok=True):
        return run(
            "release",
            op,
            "--confirm",
            "--stopped",
            "--expect",
            review["current"],
            "--sha256",
            review["candidate"]["sha256"],
            "--app",
            name,
            *deploy_args,
            ok=ok,
        )

    first = plan("app")
    activate("app", first)
    activate("app", first, ok=False)
    assert (dest / "current/app").read_bytes() == (root / "app").read_bytes()
    sock = root / "http.sock"
    proc = subprocess.Popen(
        [root / "app"],
        cwd=root,
        env={
            "TERRA_VERIFY_KEY": key,
            "TERRA_SITE_ID": "company",
            "TERRA_SOCKET": str(sock),
            "TERRA_PROFILE": "strict",
        },
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        assert "unix:" in proc.stderr.readline()
        assert sock.stat().st_mode & 0o777 == 0o660
        assert run("release", "probe", "--socket", sock, *deploy_args)["ready"]
        build("newer", 2)
        reviewed = plan("newer")
        run(
            "release",
            "rollout",
            *deploy_args,
            "--app",
            "newer",
            "--expect",
            reviewed["current"],
            "--sha256",
            reviewed["candidate"]["sha256"],
            "--confirm",
            ok=False,
        )
        assert plan("newer") == reviewed
        activate("newer", plan("newer"))
        run("release", "probe", "--socket", sock, *deploy_args, ok=False)
        activate("app", plan("app"), ok=False)
        activate("app", plan("app"), "rollback")
        assert run("release", "status", *deploy_args)["current"] == app["sha256"]
        assert not plan("newer")["can_activate"]
        journal = dest / ".terra-rollout.json"
        change = {
            "previous": app["sha256"],
            "candidate": reviewed["candidate"]["sha256"],
            "socket": str(sock),
        }
        journal.write_text(json.dumps(change))
        journal.chmod(0o600)
        assert run("release", "status", *deploy_args)["interrupted"] == change
        run("release", "plan", "--app", "newer", *deploy_args, ok=False)
        ack = ["release", "probe", "--socket", sock, *deploy_args, "--acknowledge"]
        run(*ack, change["candidate"], "--confirm", ok=False)
        run(*ack, change["previous"], ok=False)
        assert journal.exists()
        assert run(*ack, change["previous"], "--confirm")["acknowledged"]
        assert not journal.exists()
        assert not plan("newer")["can_activate"]
        with socket.socket(socket.AF_UNIX) as client:
            client.settimeout(3)
            client.connect(str(sock))
            client.sendall(
                b"GET /healthz HTTP/1.1\r\nHost: company\r\nConnection: close\r\n\r\n"
            )
            assert b"204 No Content" in client.recv(4096)
    finally:
        proc.terminate()
        proc.wait(timeout=10)
    token = secrets.token_hex(32)
    url = os.getenv("TERRA_TEST_DATABASE_URL", f"sqlite://{root}/state.sqlite?mode=rwc")
    creds = {"Authorization": "Bearer " + token}
    text = "[[!snippet]] <script>bad()</script>"
    forms = project / "webforms"
    forms.mkdir(exist_ok=True)
    spec = {
        "title": "Requests",
        "message": "Received",
        "enabled": True,
        "handlers": ["trim"],
        "fields": [
            {"key": "mail", "kind": "email", "label": "Contact", "required": True}
        ],
    }
    schema = forms / "lead.json"
    schema.write_text(json.dumps(spec))
    with (project / "templates/Base.html").open("a") as out:
        out.write("[[Form? &name=`lead`]]")
    build("no-forms", ok=False)
    for number in [1, 2]:
        if number == 2:
            spec["title"] = "Updated"
            schema.write_text(json.dumps(spec))
        name = f"office{number}"
        build(name, number, "operator")
        proc = serve(name, TERRA_OFFICE_TOKEN=token, TERRA_STATE_URL=url)
        try:
            line = proc.stderr.readline().strip()
            assert "http://127.0.0.1:" in line, line
            addr = line.split()[-1]
            inbox = addr + "/office/inbox"
            assert get("/office").ok and get("/admin").status_code == 404
            assert get("/office/inbox").status_code == 401
            if number == 1:
                result = requests.post(
                    addr + "/api/contact",
                    json={"contact": "reader", "message": text},
                    timeout=5,
                )
                assert result.status_code == 201, result.text
                item = result.json()["id"]
            items = requests.get(inbox, headers=creds, timeout=5).json()
            assert (
                len(items) == 1
                and items[0]["message"] == text
                and items[0]["id"] == item
            )
            assert items[0]["closed"] == (number == 2)
            if number == 1:
                change = {"version": 1, "closed": True}
                for expected in [204, 409]:
                    assert (
                        requests.post(
                            inbox + "/" + item, json=change, headers=creds, timeout=5
                        ).status_code
                        == expected
                    )
            assert text not in get("/").text
            html = get("/").text
            assert 'action="/api/forms/lead"' in html
            fingerprint = re.search(r'name="_schema" value="([a-f0-9]+)"', html)[1]
            if number == 1:
                previous = fingerprint
            else:
                assert previous != fingerprint

                def submit(data, addr=addr, **kwargs):
                    return requests.post(
                        addr + "/api/forms/lead", data=data, timeout=5, **kwargs
                    )

                valid = {"_schema": fingerprint, "mail": " user@example.org "}
                assert submit(dict(valid, _schema=previous)).status_code == 409
                assert submit(dict(valid, mail="invalid")).status_code == 422
                assert submit(dict(valid, extra="x")).status_code == 422
                assert (
                    submit(valid, headers={"Sec-Fetch-Site": "cross-site"}).status_code
                    == 403
                )
                assert submit(valid).text == "Received"
                rows = requests.get(inbox, headers=creds, timeout=5).json()
                assert len(rows) == 2
                lead = next(x for x in rows if x["contact"] == "form:lead")
                assert json.loads(lead["message"]) == {"mail": "user@example.org"}
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    users = []
    access = {}
    for role in ["reader", "agent", "auditor", "owner", "expired"]:
        filename = role + ".key"
        pin = run("release", "credential", "--output", filename)
        raw = (root / filename).read_text()
        assert raw not in json.dumps(pin)
        record = dict(name=role, role=role, **pin)
        if role == "expired":
            record.update(role="owner", expires=1)
        users.append(record)
        access[role] = {"Authorization": "Bearer " + raw}
    proc = serve("office2", TERRA_OFFICE_USERS=json.dumps(users), TERRA_STATE_URL=url)
    try:
        addr = proc.stderr.readline().strip().split()[-1]
        inbox = addr + "/office/inbox"
        for headers, expected in [
            (creds, 401),
            (access["expired"], 401),
            (access["auditor"], 403),
            (access["reader"], 200),
        ]:
            assert (
                requests.get(inbox, headers=headers, timeout=5).status_code == expected
            )
        for role, expected in [("reader", 403), ("auditor", 403), ("agent", 204)]:
            assert (
                requests.post(
                    inbox + "/" + lead["id"],
                    json={"version": 1, "closed": True},
                    headers=access[role],
                    timeout=5,
                ).status_code
                == expected
            )
        for role, expected in [
            ("reader", 403),
            ("agent", 403),
            ("auditor", 200),
            ("owner", 200),
        ]:
            log = requests.get(addr + "/office/audit", headers=access[role], timeout=5)
            assert log.status_code == expected, log.text
            if log.ok:
                assert sorted(r["actor"] for r in log.json()) == ["agent", "operator"]
                assert "user@example.org" not in log.text
    finally:
        proc.terminate()
        proc.wait(timeout=10)
    if url.startswith("sqlite:"):
        args = [
            "release",
            "snapshot",
            "--database",
            "state.sqlite",
            "--site",
            "company",
            "--output",
            "backup.sqlite",
            "--stopped",
            "--confirm",
        ]
        snap = run(*args)
        run(*args, ok=False)

        def restore(pin, site="company", ok=False):
            return run(
                "release",
                "restore",
                "--database",
                "backup.sqlite",
                "--output",
                "restored.sqlite",
                "--site",
                site,
                "--sha256",
                pin,
                "--confirm",
                "--stopped",
                ok=ok,
            )

        restore("0" * 64)
        restore(snap["sha256"], site="other")
        stale = root / "restored.sqlite-wal"
        stale.touch()
        restore(snap["sha256"])
        stale.unlink()
        assert not (root / "restored.sqlite").exists()
        assert restore(snap["sha256"], ok=True) == snap
        restore(snap["sha256"])
        proc = serve(
            "office2",
            TERRA_STATE_URL=f"sqlite://{root}/restored.sqlite",
            TERRA_OFFICE_USERS=json.dumps(users),
        )
        try:
            addr = proc.stderr.readline().strip().split()[-1]
            rows = requests.get(
                addr + "/office/inbox", headers=access["reader"], timeout=5
            ).json()
            assert len(rows) == 2 and all(r["closed"] for r in rows)
            log = requests.get(
                addr + "/office/audit", headers=access["auditor"], timeout=5
            ).json()
            assert len(log) == 2
        finally:
            proc.terminate()
            proc.wait(timeout=10)
        slots = root / "operator-slots"
        slots.mkdir(mode=0o700)
        policy = ["--directory", slots, "--profile", "operator", *verify]

        def switch(file, expect, extra, ok=True):
            plan_info = run("release", "plan", "--app", file, *policy)
            assert plan_info["schema_transition"] == (
                "initial" if expect == "none" else "same"
            )
            assert plan_info["schema_reversible"] == (expect != "none")
            candidate = plan_info["candidate"]
            assert len(candidate["state_schema"]) == 12
            return run(
                "release",
                "activate",
                "--app",
                file,
                *policy,
                "--sha256",
                candidate["sha256"],
                "--expect",
                expect,
                "--stopped",
                "--confirm",
                *extra,
                ok=ok,
            )

        mask = os.umask(0)
        try:
            first = switch("office1", "none", [])["current"]
        finally:
            os.umask(mask)
        assert not (slots / "releases").stat().st_mode & 0o022
        import hashlib
        import sqlite3

        target = run("release", "plan", "--app", "office2", *policy)["candidate"][
            "sha256"
        ]
        for statement, reason in [
            ("UPDATE terra_identity SET site='another'", "Operator identity mismatch"),
            (
                "DELETE FROM terra_migrations WHERE version=1",
                "Operator snapshot schema mismatch",
            ),
            ("SELECT 1", "Expected /opt/terra/"),
        ]:
            trial = root / "managed.sqlite"
            trial.write_bytes((root / "backup.sqlite").read_bytes())
            with sqlite3.connect(trial) as db:
                db.execute(statement)
            error = run(
                "release",
                "rollout",
                "--app",
                "office2",
                *policy,
                "--sha256",
                target,
                "--expect",
                first,
                "--confirm",
                "--socket-activation",
                "--backup",
                trial,
                "--backup-sha256",
                hashlib.sha256(trial.read_bytes()).hexdigest(),
                ok=False,
            )
            assert reason in error, error
        switch(
            "office2",
            first,
            ["--database", "state.sqlite", "--backup", "backup.sqlite"],
            ok=False,
        )
        assert run("release", "status", *policy)["current"] == first
        result = switch(
            "office2",
            first,
            ["--database", "state.sqlite", "--backup", "before-upgrade.sqlite"],
        )
        assert result["snapshot"]["sha256"] == snap["sha256"]
        settings = project / "runtime.json"
        model = {"fields": {"title": {"kind": "text"}, "fee": {"kind": "integer"}}}

        def candidate(seq):
            settings.write_text(json.dumps({"models": {"events": model}}))
            name = f"model-{seq}"
            build(name, seq, "operator")
            return run("release", "plan", "--app", name, *policy)

        plan3 = candidate(3)
        assert plan3["can_activate"] and not plan3["models_reversible"]
        active = switch("model-3", result["current"], [])["current"]
        model["view"] = [{"field": "fee", "tag": "p"}]
        plan4 = candidate(4)
        assert plan4["new_public_fields"] == ["events.fee"]
        assert not plan4["models_reversible"] and plan4["can_activate"]
        model["fields"]["title"]["required"] = True
        plan5 = candidate(5)
        assert not plan5["can_activate"]
        assert plan5["incompatible_fields"] == ["events.title: now required"]
        switch("model-5", active, [], ok=False)
        assert run("release", "status", *policy)["current"] == active
        assert not run("release", "plan", "--app", "office2", *policy)["can_rollback"]

        with sqlite3.connect(root / "backup.sqlite") as db:
            assert db.execute(
                "SELECT id,closed FROM terra_inbox WHERE contact='reader'"
            ).fetchone() == (
                item,
                1,
            )
        # A conflicting object in migration 2 must roll back migration 1 as well.
        broken = root / "broken.sqlite"
        with sqlite3.connect(broken) as db:
            db.execute("CREATE TABLE terra_private_files(unexpected TEXT)")

        def refuse(path):
            failing = serve(
                "office2",
                TERRA_STATE_URL=f"sqlite://{path}",
                TERRA_OFFICE_USERS=json.dumps(users),
            )
            try:
                assert failing.wait(timeout=10) != 0
            finally:
                if failing.poll() is None:
                    failing.kill()
                    failing.wait()

        refuse(broken)
        with sqlite3.connect(broken) as db:
            assert db.execute(
                "SELECT name FROM sqlite_master WHERE type='table'"
            ).fetchall() == [("terra_private_files",)]
        with sqlite3.connect(root / "restored.sqlite") as db:
            assert db.execute(
                "SELECT version FROM terra_migrations ORDER BY version"
            ).fetchall()[:2] == [(1,), (2,)]
            db.execute("UPDATE terra_migrations SET digest='invalid' WHERE version=1")
        refuse(root / "restored.sqlite")
        damaged = args.copy()
        damaged[3] = "restored.sqlite"
        damaged[7] = "invalid-copy.sqlite"
        run(*damaged, ok=False)
        assert not (root / "invalid-copy.sqlite").exists()

        digest = hashlib.sha256((root / "restored.sqlite").read_bytes()).hexdigest()
        damaged[1] = "restore"
        run(*damaged, "--sha256", digest, ok=False)
        assert not (root / "invalid-copy.sqlite").exists()
    print("Operator inbox, conflict and retained data across releases OK")
