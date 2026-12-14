"""Run against a disposable Terra instance: python3 tests/smoke.py (requires requests)."""
import base64
import re
import shutil
import socket
import subprocess
import tempfile
import time
from pathlib import Path

import requests

ROOT = Path(__file__).resolve().parents[1]
with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    PORT = sock.getsockname()[1]
BASE = f"http://127.0.0.1:{PORT}"


def login(password):
    client = requests.Session()
    for attempt in range(2):
        html = client.get(BASE + "/admin", timeout=5).text
        token = re.search(r'"X-CSRF-TOKEN": "([^"]+)"', html)[1]
        client.headers.update({"X-CSRF-TOKEN": token})
        if attempt == 0:
            res = client.post(BASE + "/admin/login", json={"password": password}, timeout=5)
            assert res.status_code == 204, res.status_code
    return client


def action(client, operation, **args):
    res = client.post(BASE + "/admin/action", json=dict(action=operation, **args), timeout=5)
    assert res.status_code == 200, (operation, res.status_code)
    return res.json()


def run(root):
    url = BASE + "/admin/site"
    assert requests.get(url).status_code == 401
    site = root.get(url).json()
    viewer = login(action(root, "create", name="reader", role="viewer")["key"])
    editor = login(action(root, "create", name="writer", role="editor")["key"])
    assert viewer.post(url, json=site).status_code == 403
    assert editor.post(BASE + "/admin/action", json={"action": "users"}).status_code == 403
    assert editor.post(url, json=dict(site, templates={})).status_code == 403
    assert requests.get(BASE + "/about").status_code == 200
    site["pages"][1]["deleted"] = True
    assert editor.post(url, json=site).ok
    assert requests.get(BASE + "/about").status_code == 404
    assert root.post(url, json=site).status_code == 409
    history = action(root, "history")
    assert history[0]["author"] == "writer"
    old = action(root, "revision", version=history[1]["version"])
    old["version"] = history[0]["version"]
    old["snippets"]["Hello"] = 'title + "!"'
    old["plugins"]["Marker"] = 'html + "HOOK"'
    old["templates"]["Base"] += "[[Hello]]"
    assert root.post(url, json=old).ok
    assert requests.get(BASE + "/about").text.endswith("О проекте!HOOK")
    image = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII="
    image_id = action(editor, "upload", name="dot.png", data=image)
    media_url = BASE + f"/media/{image_id}"
    assert requests.get(media_url).content == base64.b64decode(image)
    action(root, "delete", id=image_id)
    assert requests.get(media_url).status_code == 404
    action(root, "revoke", name="writer")
    assert editor.get(url).status_code == 401


def main():
    subprocess.run(["cargo", "build", "--locked"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        for file in ("setup.sh", "demo.json"):
            shutil.copy(ROOT / file, folder)
        subprocess.run(["sh", "setup.sh"], cwd=tmp, check=True)
        for first in (True, False):
            proc = subprocess.Popen(
                [ROOT / "target/debug/terra-cms", "serve", "--port", str(PORT)],
                cwd=tmp, stdout=subprocess.DEVNULL,
            )
            try:
                for _ in range(100):
                    if proc.poll() is not None:
                        raise RuntimeError("server exited")
                    try:
                        requests.get(BASE, timeout=1)
                        break
                    except requests.ConnectionError:
                        time.sleep(0.05)
                if first:
                    run(login((folder / "storage/admin.key").read_text().strip()))
                else:
                    assert requests.get(BASE + "/about").text.endswith("О проекте!HOOK")
            finally:
                proc.terminate()
                proc.wait(timeout=10)
    print("Terra HTTP smoke OK")


if __name__ == "__main__":
    main()
