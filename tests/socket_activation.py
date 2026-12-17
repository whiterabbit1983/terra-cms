"""Opt-in live rehearsal with disposable systemd --user units. Never installs system units."""

import hashlib
import json
import os
import secrets
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path

from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
if os.getuid() == 0:
    raise SystemExit("Run as a non-root user with a user systemd instance")
subprocess.run(["systemctl", "--user", "is-system-running"], check=True, timeout=5)
with tempfile.TemporaryDirectory(prefix="terra-sock-") as tmp:
    root = Path(tmp)
    unit = "terra-test-" + secrets.token_hex(8)
    endpoint = str(root / "http.sock")

    def cli(*args):
        p = subprocess.run(
            [exe, *args, "--json"],
            env={"PATH": ""},
            cwd=root,
            capture_output=True,
            check=True,
            timeout=45,
        )
        return json.loads(p.stdout)["data"]

    key = cli("release", "keygen", "--key", "key")["verify_key"]
    cli("new", "project")
    for version in [1, 2]:
        cli(
            "build",
            "--directory",
            "project",
            "--site",
            "test",
            "--key",
            "key",
            "--profile",
            "operator",
            "--output",
            f"app{version}",
            "--sequence",
            str(version),
        )
    active = root / "app"
    active.symlink_to("app1")
    hashes = [
        hashlib.sha256((root / f"app{i}").read_bytes()).hexdigest() for i in [1, 2]
    ]

    def probe():
        with socket.socket(socket.AF_UNIX) as client:
            client.settimeout(10)
            client.connect(endpoint)
            client.sendall(
                b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
            )
            raw = b""
            while block := client.recv(4096):
                raw += block
            assert raw.startswith(b"HTTP/1.1 204 "), raw[:128]
            return next(h for h in hashes if h.encode() in raw)

    stop = threading.Event()
    results = []
    errors = []

    def traffic():
        while not stop.is_set():
            try:
                results.append(probe())
            except (OSError, AssertionError, StopIteration) as exc:
                errors.append(str(exc))
            time.sleep(0.005)

    thread = threading.Thread(target=traffic)
    env = {
        "TERRA_VERIFY_KEY": key,
        "TERRA_SITE_ID": "test",
        "TERRA_PROFILE": "operator",
        "TERRA_SOCKET": "systemd",
        "TERRA_STATE_URL": f"sqlite://{root}/state.sqlite?mode=rwc",
        "TERRA_OFFICE_TOKEN": secrets.token_hex(32),
        "TOKIO_WORKER_THREADS": "2",
    }
    envfile = root / "config"
    envfile.write_text("".join(f"{k}={v}\n" for k, v in env.items()))
    envfile.chmod(0o600)
    try:
        subprocess.run(
            [
                "systemd-run",
                "--user",
                "--unit=" + unit,
                "--socket-property=ListenStream=" + endpoint,
                "--socket-property=SocketMode=0600",
                "--property=EnvironmentFile=" + str(envfile),
                "--property=NoNewPrivileges=yes",
                "--property=TimeoutStopSec=10s",
                "--property=UMask=0077",
                str(active),
            ],
            check=True,
            timeout=15,
        )
        assert probe() == hashes[0]
        thread.start()
        time.sleep(0.15)
        for version in [2, 1, 2]:
            pending = root / "pending"
            pending.symlink_to(f"app{version}")
            pending.replace(active)
            # Start a request before SIGTERM but finish its headers during drain.
            with socket.socket(socket.AF_UNIX) as slow:
                slow.settimeout(10)
                slow.connect(endpoint)
                slow.sendall(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\n")
                time.sleep(0.04)
                with subprocess.Popen(
                    ["systemctl", "--user", "restart", unit + ".service"]
                ) as restart:
                    time.sleep(0.09)
                    slow.sendall(b"Connection: close\r\n\r\n")
                    assert slow.recv(4096).startswith(b"HTTP/1.1 204 ")
                    assert restart.wait(timeout=20) == 0
            assert probe() == hashes[version - 1]
            time.sleep(0.15)
        stop.set()
        thread.join(timeout=12)
        assert not errors, errors[:5]
        assert set(results) == set(hashes)
        print(
            f"Live systemd user socket: {len(results)} probes during three Operator restarts, no observed failures"
        )
    finally:
        stop.set()
        if thread.is_alive():
            thread.join(timeout=12)
        subprocess.run(
            ["systemctl", "--user", "stop", unit + ".socket", unit + ".service"],
            check=False,
            timeout=20,
        )
