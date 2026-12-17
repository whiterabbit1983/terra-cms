"""Rehearse a cold restore and compare public, Office and private operations over HTTP."""

import json
import subprocess
import time

import requests


def rehearse(
    exe, folder, runtime, env, trial_url, auth, alice, expected, private, gallery
):
    start = time.monotonic()
    pg = trial_url.startswith("postgres:")
    source = "postgres:commerce" if pg else "shop.sqlite"
    target = "postgres:drill" if pg else "drill.sqlite"

    def transfer(*args):
        process = subprocess.run(
            [
                exe,
                "release",
                *args,
                "--site",
                "shop",
                "--stopped",
                "--confirm",
                "--json",
            ],
            cwd=folder,
            env={
                "PATH": "",
                "TERRA_SNAPSHOT_URL": env["TERRA_STATE_URL"],
                "TERRA_RESTORE_URL": trial_url,
            },
            text=True,
            capture_output=True,
            timeout=60,
            check=False,
        )
        assert not process.returncode, process.stdout[:300]
        return json.loads(process.stdout)["data"]

    snapshot = transfer("snapshot", "--database", source, "--output", "drill.backup")
    copied = time.monotonic()
    transfer(
        "restore",
        "--database",
        "drill.backup",
        "--output",
        target,
        "--sha256",
        snapshot["sha256"],
    )
    restored = time.monotonic()
    proc = subprocess.Popen(
        [runtime],
        cwd=folder,
        stderr=subprocess.PIPE,
        text=True,
        env={**env, "TERRA_STATE_URL": trial_url},
    )
    try:
        line = proc.stderr.readline()
        assert "http://127.0.0.1:" in line, line
        addr = line.split()[-1]

        def get(path, headers=None):
            return requests.get(addr + path, headers=headers, timeout=5)

        assert get("/healthz").status_code == 204
        for role in ["alice", "bob"]:
            assert get("/api/member", auth[role]).status_code == 401
        login = requests.post(
            addr + "/api/member/login", json={"key": alice}, timeout=5
        )
        assert login.status_code == 204
        credentials = {
            **auth,
            "alice": {"Cookie": login.headers["set-cookie"].split(";")[0]},
        }
        for (path, role), value in expected.items():
            reply = get(path, credentials.get(role))
            assert reply.ok and reply.json() == value, (path, role)
        url, payload = private
        assert get(url, credentials["alice"]).content == payload
        assert get(url).status_code == 401
        ident, raw = gallery
        assert get("/api/gallery/" + ident).content == raw
        print(
            f"{target}: snapshot {copied - start:.2f}s, restore {restored - copied:.2f}s, restart and HTTP comparisons {time.monotonic() - restored:.2f}s"
        )
    finally:
        proc.terminate()
        proc.wait(timeout=10)
