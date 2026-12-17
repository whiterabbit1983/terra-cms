"""Disposable Ubuntu hosted runner only: real system manager, deployer crash, live backup."""

import atexit
import json
import os
import secrets
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path

if os.getenv("RUNNER_ENVIRONMENT") != "github-hosted" or os.getuid() != 0:
    raise SystemExit("Requires a disposable hosted Ubuntu runner")
repo = Path(__file__).resolve().parents[1]
exe = repo / "target/debug/terra-cms"
site = "ci" + secrets.token_hex(5)
user = "terra-" + site
unit = "terra-immutable@" + site
base = Path("/opt/terra") / site
endpoint = "/run/" + user + ".sock"
db = Path("/var/lib") / user / "inbox.sqlite"
conf = Path("/etc/terra") / site


def cmd(*args, check=True):
    return subprocess.run(args, cwd=root, check=check, timeout=90)


def cli(*args):
    result = subprocess.run(
        [exe, *args, "--json"],
        cwd=root,
        timeout=90,
        stdout=subprocess.PIPE,
        check=False,
    )
    assert result.returncode == 0, result.stdout
    return json.loads(result.stdout)["data"]


def probe():
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(15)
        s.connect(endpoint)
        s.sendall(
            b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        data = b""
        while block := s.recv(8192):
            data += block
        assert data.startswith(b"HTTP/1.1 204 "), data[:100]
        return next(d for d in hashes if d.encode() in data)


stop = threading.Event()
seen = []
errors = []


def traffic():
    while not stop.is_set():
        try:
            seen.append(probe())
        except (OSError, AssertionError, StopIteration) as e:
            errors.append(repr(e))
        time.sleep(0.02)


thread = threading.Thread(target=traffic)
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    # The hosted runner can inherit umask 000. Never create writable parents.
    os.umask(0o022)
    # /opt itself can also be 0777 on these disposable images.
    opt = Path("/opt")
    mode = opt.stat().st_mode & 0o7777
    if mode & 0o022:
        assert opt.stat().st_uid == 0 and not opt.is_symlink()
        atexit.register(opt.chmod, mode)
        opt.chmod(mode & ~0o022)
    base.parent.mkdir(mode=0o755)
    base.mkdir(mode=0o755)
    cmd("namei", "-l", base)
    conf.mkdir(parents=True, mode=0o700)
    cmd(
        "useradd",
        "--system",
        "--user-group",
        "--no-create-home",
        "--shell",
        "/usr/sbin/nologin",
        user,
    )
    pin = cli("release", "keygen", "--key", "key")["verify_key"]
    cli("new", "project")
    hashes = [
        cli(
            "build",
            "--directory",
            "project",
            "--site",
            site,
            "--profile",
            "operator",
            "--key",
            "key",
            "--sequence",
            str(i),
            "--output",
            f"app{i}",
        )["sha256"]
        for i in range(3, 6)
    ]
    args = [
        "--site",
        site,
        "--profile",
        "operator",
        "--directory",
        base,
        "--verify-key",
        pin,
    ]
    cli(
        "release",
        "activate",
        *args,
        "--app",
        "app3",
        "--expect",
        "none",
        "--sha256",
        hashes[0],
        "--stopped",
        "--confirm",
    )
    (conf / "environment").write_text(
        f"TERRA_SITE_ID={site}\nTERRA_PROFILE=operator\nTERRA_VERIFY_KEY={pin}\nTERRA_SOCKET=systemd\nTERRA_STATE_URL=sqlite://{db}?mode=rwc\nTERRA_OFFICE_TOKEN={secrets.token_hex(32)}\n"
    )
    for kind in ["service", "socket"]:
        path = Path("/run/systemd/system") / (unit + "." + kind)
        with path.open("x") as f:
            f.write((repo / "deploy" / ("terra-immutable@." + kind)).read_text())
            if kind == "service":
                # Hold the restart long enough to kill only the deployer after link selection.
                f.write("\n[Service]\nExecStop=/usr/bin/sleep 1\n")
    cmd("systemctl", "daemon-reload")
    try:
        cmd("systemctl", "start", unit + ".socket", unit + ".service")
        assert probe() == hashes[0]
        assert db.owner() == user
        assert (
            cmd(
                "runuser",
                "-u",
                user,
                "--",
                "test",
                "-w",
                base / "current/app",
                check=False,
            ).returncode
            == 1
        )
        copies = root / "copies"
        copies.mkdir(mode=0o700)
        snap = cli(
            "release",
            "scheduled",
            "--site",
            site,
            "--database",
            db,
            "--directory",
            copies,
            "--confirm",
        )
        cli(
            "release",
            "restore",
            "--site",
            site,
            "--database",
            snap["path"],
            "--output",
            root / "trial.sqlite",
            "--sha256",
            snap["sha256"],
            "--stopped",
            "--confirm",
        )
        rollout = [
            "release",
            "rollout",
            *args,
            "--socket-activation",
            "--backup",
            snap["path"],
            "--backup-sha256",
            snap["sha256"],
            "--confirm",
        ]
        thread.start()
        time.sleep(0.25)
        assert cli(
            *rollout, "--app", "app4", "--expect", hashes[0], "--sha256", hashes[1]
        )["ready"]
        assert probe() == hashes[1]
        with subprocess.Popen(
            [
                exe,
                *rollout,
                "--app",
                "app5",
                "--expect",
                hashes[1],
                "--sha256",
                hashes[2],
            ],
            cwd=root,
        ) as deploy:
            deadline = time.monotonic() + 30
            while (base / "current").readlink().name != hashes[2]:
                assert deploy.poll() is None and time.monotonic() < deadline
                time.sleep(0.01)
            time.sleep(0.2)
            assert deploy.poll() is None
            deploy.kill()
            deploy.wait(timeout=5)
        status = cli("release", "status", *args)
        assert status["interrupted"]["candidate"] == hashes[2]
        deadline = time.monotonic() + 15
        while probe() != hashes[2]:
            assert time.monotonic() < deadline
            time.sleep(0.05)
        assert cli(
            "release",
            "probe",
            *args,
            "--socket",
            endpoint,
            "--acknowledge",
            hashes[2],
            "--confirm",
        )["acknowledged"]
        assert not cli("release", "status", *args).get("interrupted")
        stop.set()
        thread.join(timeout=20)
        assert not errors and set(seen) == set(hashes), (errors, seen[:2])
        print(
            "System service rollout, restored snapshot and interrupted deployer recovery:",
            len(seen),
            "probes",
        )
    finally:
        stop.set()
        if errors or set(seen) != set(hashes):
            cmd(
                "journalctl",
                "--no-pager",
                "-u",
                unit + ".service",
                "-n",
                "20",
                check=False,
            )
        cmd("systemctl", "stop", unit + ".socket", unit + ".service", check=False)
        if thread.is_alive():
            thread.join(timeout=20)
