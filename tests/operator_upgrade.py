"""Offline rehearsal with two trusted bundled builders and a disposable SQLite site."""

import argparse
import json
import secrets
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT

parser = argparse.ArgumentParser()
parser.add_argument("--previous", required=True, type=Path)
parser.add_argument("--current", type=Path, default=ROOT / "target/release/terra-cms")
args = parser.parse_args()
old = args.previous.resolve(strict=True)
new = args.current.resolve(strict=True)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    slots = root / "slots"
    slots.mkdir(mode=0o700)

    def cli(exe, *cmd, ok=True):
        r = subprocess.run(
            [exe, *cmd, "--json"],
            env={"PATH": ""},
            cwd=root,
            text=True,
            capture_output=True,
            timeout=60,
            check=False,
        )
        assert (r.returncode == 0) == ok, (cmd, r.stdout[:400], r.stderr[:400])
        if ok:
            return json.loads(r.stdout)["data"]
        return json.loads(r.stdout)["error"]

    pin = cli(old, "release", "keygen", "--key", "key")["verify_key"]
    cli(old, "new", "site")
    (root / "site/accounts.json").write_text('{"registration":"invite"}')
    policy = [
        "--directory",
        slots,
        "--site",
        "company",
        "--profile",
        "operator",
        "--verify-key",
        pin,
    ]

    def build(exe, name, seq):
        return cli(
            exe,
            "build",
            "--directory",
            "site",
            "--profile",
            "operator",
            "--site",
            "company",
            "--key",
            "key",
            "--sequence",
            str(seq),
            "--output",
            name,
        )

    first = build(old, "before", 1)
    second = build(new, "after", 2)
    assert 0 < len(first["state_schema"]) < len(second["state_schema"]), (
        "Use an older, signed schema chain"
    )

    def select(exe, mode, app, previous, digest, *extra, ok=True):
        return cli(
            exe,
            "release",
            mode,
            *policy,
            "--app",
            app,
            "--expect",
            previous,
            "--sha256",
            digest,
            "--confirm",
            "--stopped",
            *extra,
            ok=ok,
        )

    select(old, "activate", "before", "none", first["sha256"])
    token = secrets.token_hex(32)
    headers = {"Authorization": "Bearer " + token}

    def start(exe, db):
        p = subprocess.Popen(
            [exe],
            cwd=root,
            env={
                "TERRA_VERIFY_KEY": pin,
                "TERRA_SITE_ID": "company",
                "TERRA_PORT": "0",
                "TERRA_PROFILE": "operator",
                "TERRA_STATE_URL": f"sqlite://{root}/{db}?mode=rwc",
                "TERRA_OFFICE_TOKEN": token,
            },
            stderr=subprocess.PIPE,
            text=True,
        )
        try:
            line = p.stderr.readline()
            assert "http://127.0.0.1:" in line, line
            return p, line.split()[-1]
        except BaseException:
            p.terminate()
            p.wait(timeout=10)
            raise

    p, host = start(slots / "current/app", "state.sqlite")
    try:
        invite = requests.post(
            host + "/office/invitations", headers=headers, json={}, timeout=5
        ).json()["invitation"]
        account = requests.post(
            host + "/api/member/register",
            json={"invitation": invite, "display": "Trial"},
            timeout=5,
        ).json()
        login = requests.post(
            host + "/api/member/login", json={"key": account["key"]}, timeout=5
        )
        cookie = {"Cookie": login.headers["set-cookie"].split(";")[0]}
    finally:
        p.terminate()
        p.wait(timeout=10)
    plan = cli(new, "release", "plan", *policy, "--app", "after")
    assert plan["schema_transition"] == "upgrade" and not plan["schema_reversible"]
    result = select(
        new,
        "activate",
        "after",
        first["sha256"],
        second["sha256"],
        "--database",
        "state.sqlite",
        "--backup",
        "snapshot.sqlite",
    )
    p, host = start(slots / "current/app", "state.sqlite")
    try:
        assert (
            requests.get(host + "/api/member", headers=cookie, timeout=5).json()["id"]
            == account["id"]
        )
        assert (
            requests.get(host + "/office/members", headers=headers, timeout=5).json()[
                0
            ]["display"]
            == "Trial"
        )
    finally:
        p.terminate()
        p.wait(timeout=10)
    assert not cli(new, "release", "plan", *policy, "--app", "before")["can_rollback"]
    select(new, "rollback", "before", second["sha256"], first["sha256"], ok=False)
    assert cli(new, "release", "status", *policy)["current"] == second["sha256"]
    cli(
        new,
        "release",
        "restore",
        "--database",
        "snapshot.sqlite",
        "--output",
        "trial.sqlite",
        "--site",
        "company",
        "--sha256",
        result["snapshot"]["sha256"],
        "--stopped",
        "--confirm",
    )
    p, host = start(root / "before", "trial.sqlite")
    try:
        assert (
            requests.get(host + "/api/member", headers=cookie, timeout=5).status_code
            == 401
        )
        assert (
            requests.post(
                host + "/api/member/login", json={"key": account["key"]}, timeout=5
            ).status_code
            == 204
        )
    finally:
        p.terminate()
        p.wait(timeout=10)
    print(
        f"Operator migration {len(first['state_schema']) - 1} → {len(second['state_schema']) - 1}, member retained, incompatible rollback refused and independent recovery OK"
    )
