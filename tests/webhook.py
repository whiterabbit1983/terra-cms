"""Check signed commit delivery and retry against a loopback-only receiver."""

import base64
import hmac
import json
import os
import queue
import shutil
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import requests
from replica import ROOT, serve

secret = os.urandom(32)
messages = queue.Queue()


class Receiver(BaseHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        ts = self.headers["X-Terra-Time"]
        expected = hmac.digest(secret, ts.encode() + b"." + body, "sha256").hex()
        assert hmac.compare_digest(self.headers["X-Terra-Signature"], expected)
        assert abs(time.time() - int(ts)) < 30
        assert self.path == "/commit"
        messages.put(json.loads(body))
        self.send_response(503 if not self.server.retry else 204)
        self.server.retry = True
        self.end_headers()


with (
    ThreadingHTTPServer(("127.0.0.1", 0), Receiver) as receiver,
    tempfile.TemporaryDirectory() as work,
):
    receiver.retry = False
    threading.Thread(target=receiver.serve_forever, daemon=True).start()
    folder = Path(work)
    for name in ("demo.json", "setup.sh"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    env = {
        "TERRA_WEBHOOK_URL": f"http://127.0.0.1:{receiver.server_port}/commit",
        "TERRA_WEBHOOK_KEY": base64.b64encode(secret).decode(),
    }
    with serve(folder, extra=env) as primary:
        api = primary + "/admin/v1"
        client = requests.Session()

        def refresh():
            client.headers["X-CSRF-TOKEN"] = client.get(api + "/session").json()["csrf"]

        refresh()
        client.post(
            api + "/login",
            json={"password": (folder / "storage/admin.key").read_text().strip()},
        ).raise_for_status()
        refresh()
        item = client.get(api + "/pages/2").json()
        item["page"]["content"] = "Never send this body"
        change = item | {"action": "save"}
        v = client.post(api + "/pages", json=change).json()
        assert client.post(api + "/pages", json=change).status_code == 409
        event = messages.get(timeout=8)
        assert messages.get(timeout=8) == event
        assert event["version"] == v and event["changes"] == {"resource.update": 1}
        assert set(event) == {"id", "version", "ts", "changes"}
        print("Signed webhook retry OK")
    receiver.shutdown()
