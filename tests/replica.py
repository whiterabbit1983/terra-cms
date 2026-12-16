"""One writer, one public page process, one disposable database."""

import json
import os
import shutil
import socket
import subprocess
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

import requests

ROOT = Path(__file__).resolve().parents[1]


@contextmanager
def serve(
    folder,
    replica=False,
    extra=None,
    binary=ROOT / "target/debug/terra-cms",
    startup_attempts=120,
    on_start=None,
    startup_timeout=5,
):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.startswith(("TERRA_", "APP_", "SESSION_"))
    }
    env.update(extra or {})
    if replica:
        env["TERRA_PUBLIC_REPLICA"] = "1"
    base = f"http://127.0.0.1:{port}"
    proc = subprocess.Popen(
        [binary, "serve", "--port", str(port)],
        cwd=folder,
        env=env,
    )
    try:
        if on_start:
            on_start(proc)
        for _ in range(startup_attempts):
            try:
                requests.get(base + "/", timeout=startup_timeout).raise_for_status()
                break
            except requests.ConnectionError:
                assert proc.poll() is None
                time.sleep(0.1)
        else:
            raise TimeoutError
        yield base
    finally:
        proc.terminate()
        proc.wait(timeout=30)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        for name in ("demo.json", "setup.sh"):
            shutil.copy(ROOT / name, folder)
        subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
        with serve(folder) as primary, serve(folder, True) as reader:
            for node, role in ((primary, "writer"), (reader, "replica")):
                health = requests.get(node + "/account/ready", timeout=6)
                assert health.status_code == 204 and not health.content
                assert (
                    health.headers["X-Terra-Role"] == role
                    and health.headers["Cache-Control"] == "no-store"
                )
            assert requests.get(reader + "/admin").status_code == 404
            assert requests.get(reader + "/admin/site").status_code == 404
            client = requests.Session()
            api = primary + "/admin/v1"

            def refresh():
                client.headers["X-CSRF-TOKEN"] = client.get(api + "/session").json()[
                    "csrf"
                ]

            refresh()
            client.post(
                api + "/login",
                json={"password": (folder / "storage/admin.key").read_text().strip()},
            ).raise_for_status()
            refresh()
            assert requests.get(reader + "/about").ok
            packages = primary + "/admin/packages"
            stamp = json.loads((ROOT / "target/packages/stamp.json").read_text())
            client.post(
                packages, json={"action": "install", "package": stamp}
            ).raise_for_status()
            for enabled in (True, False):
                client.post(
                    packages,
                    json={"action": "enable", "name": "Stamp", "enabled": enabled},
                ).raise_for_status()
                assert (
                    "<!-- Stamp -->" in requests.get(reader + "/about").text
                ) == enabled
            client.post(
                primary + "/admin/action", json={"action": "clear"}
            ).raise_for_status()
            assert requests.get(reader + "/about").ok
            item = client.get(api + "/pages/2").json()
            assert item["page"]["slug"] == "about"
            item["page"]["title"] = "Replica marker"
            item["page"]["content"] = "draw " * 1200 + "ReplicaBody"
            client.post(
                api + "/pages", json=item | {"action": "save"}
            ).raise_for_status()
            assert requests.get(reader + "/account/ready", timeout=6).status_code == 204
            assert "Replica marker" in requests.get(reader + "/about").text
            assert "ReplicaBody" in requests.get(reader + "/about?fresh").text
            item = client.get(api + "/pages/2").json()
            item["page"]["published"] = False
            client.post(
                api + "/pages", json=item | {"action": "save"}
            ).raise_for_status()
            assert requests.get(reader + "/about").status_code == 404
            print("Replica refresh OK")
