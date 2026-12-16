"""Install without a checkout, then verify private metrics and opt-in retention."""

import os
import secrets
import sqlite3
import subprocess
import tempfile
import time
from pathlib import Path

import requests
from grid_scale import ROOT, login
from replica import serve

binary = ROOT / "target/debug/terra-cms"
safe = {
    k: v
    for k, v in os.environ.items()
    if not k.startswith(("TERRA_", "APP_", "SESSION_"))
}


def run(*args, ok=True, **extra):
    result = subprocess.run(
        [binary, *args],
        check=False,
        cwd=work,
        env=safe | extra,
        capture_output=True,
        timeout=15,
    )
    assert (result.returncode == 0) == ok, (args, result.stderr)
    return result.stdout + result.stderr


def prune(base):
    client = login(base, key)
    url = base + "/admin/jobs"
    job = client.post(
        url,
        json={"action": "schedule", "kind": "prune", "due": 0, "period": 0},
        timeout=10,
    ).json()
    for _ in range(80):
        jobs = client.post(url, json={"action": "list"}, timeout=10).json()
        state = next(j["state"] for j in jobs if j["id"] == job["id"])
        if state == "done":
            return
        assert state != "failed"
        time.sleep(0.2)
    raise TimeoutError("prune")


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    run("init", "http://example.org", ok=False)
    assert not (work / "storage").exists()
    run("init")
    admin = work / "storage/admin.key"
    key = admin.read_text().strip()
    run("init", ok=False)
    assert key == admin.read_text().strip()
    run("doctor")
    assert not (work / "storage/terra.sqlite").exists()
    run("doctor", "--production", ok=False)
    run("doctor", TERRA_APPLICANT_DAYS="0", ok=False)
    run("doctor", TERRA_METRICS_TOKEN="short", ok=False)
    assert b"private-test-value" not in run(
        "doctor", APP_KEY="private-test-value", ok=False
    )
    admin.chmod(0o644)
    run("doctor", ok=False)
    admin.chmod(0o600)
    run("schema", "apply")
    with serve(work, extra={"TERRA_SCHEMA_MODE": "check"}) as base:
        assert requests.get(base + "/account/metrics", timeout=10).status_code == 404
    db = work / "storage/terra.sqlite"
    with sqlite3.connect(db) as con:
        for name, created in [("old", 1), ("new", int(time.time()))]:
            con.execute(
                "INSERT INTO applicants VALUES(?,?,?,?)", (name, name, "test", created)
            )
            con.execute("INSERT INTO signup_data VALUES(?,?)", (name, "{}"))
    with serve(work) as base:
        prune(base)
    assert con.execute("SELECT COUNT(*) FROM applicants").fetchone() == (2,)
    token = secrets.token_hex(32)
    with serve(
        work, extra={"TERRA_METRICS_TOKEN": token, "TERRA_APPLICANT_DAYS": "30"}
    ) as base:
        url = base + "/account/metrics"
        assert requests.get(url, timeout=10).status_code == 403
        response = requests.get(
            url, headers={"Authorization": "Bearer " + token}, timeout=10
        )
        assert response.ok and "terra_public_requests_total " in response.text
        assert token not in response.text and key not in response.text
        prune(base)
    for table in ("applicants", "signup_data"):
        assert con.execute(f"SELECT id FROM {table}").fetchall() == [("new",)]
    con.close()

with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    run("init", "https://example.org")
    run("doctor", "--production", TERRA_SCHEMA_MODE="check")
    run("doctor", "--production", TERRA_SCHEMA_MODE="check", APP_DEBUG="true", ok=False)

print("Offline install, production preflight, metrics and opt-in retention OK")
