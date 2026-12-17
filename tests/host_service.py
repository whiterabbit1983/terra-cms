"""Disposable GitHub-hosted runners only. Never run on an operator's workstation."""

import http.client
import json
import os
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

if os.getenv("RUNNER_ENVIRONMENT") != "github-hosted" or sys.platform not in (
    "darwin",
    "win32",
):
    raise SystemExit("Requires a disposable hosted Windows/macOS runner")
win = sys.platform == "win32"
exe = Path("target/debug/terra-cms" + (".exe" if win else "")).resolve()
site = "ci" + secrets.token_hex(4)
name = "Terra-" + site if win else "org.terra.site." + site
user = "NT SERVICE\\" + name if win else "_terra_" + site
base = Path(r"C:\ProgramData\Terra" if win else "/Library/Terra")
directory = base / ("terra-" + site if win else site)
app = directory / ("app.exe" if win else "site.app")
state = directory / "state"


def run(*args, admin=False, ok=True):
    cmd = (["sudo", "-n"] if admin and not win else []) + list(args)
    p = subprocess.run(
        cmd, check=False, capture_output=True, text=True, timeout=90, cwd=root
    )
    assert (p.returncode == 0) == ok, (args, p.stdout, p.stderr)
    return p.stdout.strip()


def cli(*args, **kwargs):
    out = run(exe, *args, "--json", **kwargs)
    if kwargs.get("ok", True):
        return json.loads(out)["data"]


def wait_ready():
    for _ in range(120):
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
        try:
            c.request("GET", "/healthz")
            r = c.getresponse()
            assert r.status == 204 and r.getheader("x-terra-release") == digest
            assert (
                (state / "inbox.sqlite").is_file()
                if win
                else run("test", "-f", state / "inbox.sqlite", admin=True) == ""
            )
            return
        except OSError:
            time.sleep(0.25)
        finally:
            c.close()
    raise AssertionError(
        "Service not ready: "
        + (
            run("sc.exe", "query", name)
            if win
            else run("launchctl", "print", "system/" + name, admin=True)
        )
    )


def stop_windows():
    run("sc.exe", "stop", name)
    for _ in range(100):
        if "STOPPED" in run("sc.exe", "query", name):
            return
        time.sleep(0.25)
    raise AssertionError("Windows service did not stop")


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = str(sock.getsockname()[1])
    pin = cli("release", "keygen", "--key", "key")["verify_key"]
    owner = cli("release", "credential", "--output", "owner")["sha256"]
    cli("new", "project")
    build = cli(
        "build",
        "--directory",
        "project",
        "--key",
        "key",
        "--profile",
        "operator",
        "--site",
        site,
        "--sequence",
        "1",
        "--output",
        app.name,
    )
    digest = build["sha256"]
    args = [
        "release",
        "service",
        "--site",
        site,
        "--verify-key",
        pin,
        "--port",
        port,
        "--profile",
        "operator",
        "--owner-sha256",
        owner,
    ]
    if win:
        directory.mkdir(parents=True)
        run(
            "icacls",
            directory,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:(OI)(CI)F",
            "*S-1-5-18:(OI)(CI)F",
        )
        state.mkdir()
        shutil.copyfile(root / app.name, app)
        run("icacls", app, "/reset")
    else:
        uid = str(5000 + secrets.randbelow(10000))
        assert not run("dscl", ".", "-search", "/Users", "UniqueID", uid)
        record = "/Users/" + user
        for fields in [
            (),
            ("UniqueID", uid),
            ("PrimaryGroupID", "20"),
            ("UserShell", "/usr/bin/false"),
            ("NFSHomeDirectory", "/var/empty"),
        ]:
            run("dscl", ".", "-create", record, *fields, admin=True)
        run("mkdir", "-p", base, admin=True)
        run("mkdir", directory, admin=True)
        run("cp", "-R", root / app.name, app, admin=True)
        run("chown", "-R", "root:wheel", app, admin=True)
        run("chmod", "-R", "u=rwX,go=rX", app, admin=True)
        run("mkdir", "-m", "700", state, admin=True)
        run("chown", user, state, admin=True)
    plan = cli(*args, admin=True)
    assert plan["sha256"] == digest and plan["user"] == user and plan["name"] == name
    cli(
        *args,
        "--action",
        "install",
        "--sha256",
        "0" * 64,
        "--confirm",
        admin=True,
        ok=False,
    )
    args += ["--sha256", digest, "--confirm", "--action"]
    cli(*args, "install", admin=True)
    try:
        if win:
            run("icacls", directory, "/grant", user + ":(OI)(CI)RX")
            run("icacls", state, "/grant", user + ":(OI)(CI)M")
            assert user in run("sc.exe", "qc", name)
            acl = run("icacls", app)
            assert user in acl and "(RX)" in acl
            run("sc.exe", "start", name)
        wait_ready()
        if win:
            stop_windows()
            run("sc.exe", "start", name)
        else:
            assert run("stat", "-f", "%Su", state / "inbox.sqlite", admin=True) == user
            run(
                "sudo",
                "-n",
                "-u",
                user,
                "test",
                "-w",
                app / "Contents/MacOS/terra",
                ok=False,
            )
            run("launchctl", "kickstart", "-k", "system/" + name, admin=True)
        wait_ready()
    finally:
        if win and "RUNNING" in run("sc.exe", "query", name):
            stop_windows()
        cli(*args, "remove", admin=True)
    if win:
        run("sc.exe", "query", name, ok=False)
    else:
        assert not Path("/Library/LaunchDaemons", name + ".plist").exists()
        run("dscl", ".", "-delete", record, admin=True)
    print("Operator service installed, checked, restarted and removed:", name)
