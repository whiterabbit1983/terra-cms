"""Run against a disposable Terra instance: python3 tests/smoke.py (requires requests)."""
import base64
import os
import json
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


def import_check(root, folder):
    fixture = {
        "site_content": [
            dict(id=5, pagetitle="Start", template=8, published=1),
            dict(id=1, parent=5, alias="other", pagetitle="Other", template=8, published=1),
            dict(id=2, alias="alias", pagetitle="Alias", published=1, class_key="modSymLink", content="1"),
            dict(id=3, alias="link", pagetitle="Link", published=1, class_key="modWebLink", content="[[~1]]"),
            dict(id=4, alias="file", pagetitle="File", published=1, class_key="modStaticResource", content="article.md"),
            dict(id=6, alias="outside", pagetitle="Outside", published=1, class_key="modWebLink", content="https://example.org/docs"),
        ],
        "site_templates": [dict(id=8, templatename="Original", content="[[$Header]] [[*price]] [[~1]]")],
        "site_htmlsnippets": [dict(id=7, name="Header", snippet="[[*pagetitle]]")],
        "site_tmplvars": [dict(id=3, name="price")],
        "site_tmplvar_contentvalues": [dict(tmplvarid=3, contentid=5, value="19")],
    }
    source = folder / "export.json"
    dest = folder / "imported.json"
    source.write_text(json.dumps(fixture))
    subprocess.run(["python3", ROOT / "scripts/import_modx.py", "--export", source,
                    "--home", "5", "--out", dest], check=True)
    preview = root.post(BASE + "/admin/preview", json=dict(id=1, site=json.loads(dest.read_text())))
    assert preview.text == "Start 19 /other", preview.text[:100]
    url = BASE + "/admin/site"
    original = root.get(url).json()
    migrated = json.loads(dest.read_text())
    migrated["version"] = original["version"]

    def save():
        result = root.post(url, json=migrated)
        assert result.ok, result.text
        migrated["version"] = result.json()

    save()
    assert requests.get(BASE + "/alias").text == "Other  /other"
    for path, target in [("/link", "/other"), ("/outside", "https://example.org/docs")]:
        result = requests.get(BASE + path, allow_redirects=False)
        assert result.status_code == 302 and result.headers["Location"] == target
    assert requests.get(BASE + "/file").status_code == 404
    file = folder / "storage/public/article.md"
    file.write_text("**First**")
    assert "<strong>First</strong>" in requests.get(BASE + "/file").text
    file.write_text("Second")
    assert "Second" in requests.get(BASE + "/file").text
    source_page = next(p for p in migrated["pages"] if p["slug"] == "other")
    source_page.update(title="Updated", slug="changed")
    save()
    assert requests.get(BASE + "/alias").text == "Updated  /changed"
    assert requests.get(BASE + "/link", allow_redirects=False).headers["Location"] == "/changed"
    source_page["published"] = False
    save()
    for path in ["/alias", "/link"]:
        assert requests.get(BASE + path, allow_redirects=False).status_code == 404
    original["version"] = migrated["version"]
    assert root.post(url, json=original).ok


def extras(root, editor):
    url = BASE + "/admin/site"
    snapshot = root.get(url).json()
    snapshot["groups"] = {"news": [3]}
    snapshot["policies"] = {"writer": {"groups": ["news"], "grants": ["edit", "publish"]}}
    snapshot["categories"] = {"templates:Base": "Layout"}
    snapshot["pages"][2]["domain"] = "news.test"
    snapshot["pages"][3]["slug"] = "pines"
    assert root.post(url, json=snapshot).ok
    assert requests.get(BASE + "/pines", headers={"Host": "news.test"}).ok
    assert requests.get(BASE + "/pines", headers={"Host": "other.test"}).status_code == 404
    writer = login(action(root, "create", name="custom", role="writer")["key"])
    site = writer.get(url).json()
    assert site["pages"][0]["restricted"] and site["pages"][0]["content"] == ""
    assert site["pages"][3]["content"]
    assert site["categories"]["templates:Base"] == "Layout"
    res = writer.post(BASE + "/admin/resources", json=dict(version=site["version"], action="batch",
                                                          command="unpublish", ids=[2, 4]))
    assert res.status_code == 403
    assert root.get(url).json()["version"] == site["version"]
    site["pages"][3]["title"] = "Allowed"
    assert writer.post(url, json=site).ok
    assert root.get(url).json()["pages"][0]["content"] == snapshot["pages"][0]["content"]
    site = writer.get(url).json()
    site["pages"][1]["title"] = "Denied"
    assert writer.post(url, json=site).status_code == 403
    files = BASE + "/admin/files"

    def local(op, path, **args):
        return root.post(files, json=dict(source="local", path=path, action=op, **args))

    assert local("mkdir", "manuals").ok
    assert local("upload", "manuals/read.txt", data="b2s=").ok
    assert local("list", "manuals").json()["items"][0]["name"] == "read.txt"
    assert local("move", "manuals/read.txt", dest="read.txt").ok
    assert requests.get(BASE + "/files/local/read.txt").content == b"ok"
    assert not local("list", "../").ok
    assert local("delete", "read.txt").ok
    assert requests.get(BASE + "/files/external/test.txt").content == b"mount"
    assert not root.post(files, json=dict(source="external", path="test.txt", action="delete")).ok
    packages = BASE + "/admin/packages"
    assert editor.post(packages, json={"action": "list"}).status_code == 403
    if os.getenv("TERRA_TEST_WASM"):
        pkg = json.loads((ROOT / "target/packages/stamp.json").read_text())
        def package(op, **args):
            res = root.post(packages, json=dict(action=op, **args))
            assert res.ok, (op, res.text)
            return res.json()
        package("install", package=pkg)
        assert not package("list")[0]["enabled"]
        package("enable", name="Stamp", enabled=True)
        assert requests.get(BASE + "/about").text.endswith("<!-- Stamp -->")
        site = root.get(url).json()
        site["templates"]["Base"] = "[[@Stamp:upper]]"
        res = root.post(BASE + "/admin/preview", json=dict(site=site, id=1))
        assert res.text == "HELLO FROM STAMPHOOK<!-- Stamp -->", res.text[-100:]
        package("remove", name="Stamp")
        assert package("list") == []


def resource_writes(root, editor, viewer):
    url = BASE + "/admin/resources"
    snapshot = BASE + "/admin/site"
    original = root.get(snapshot).json()
    base = original["version"]

    def change(client, version, status=200, **values):
        res = client.post(url, json=dict(version=version, **values), timeout=5)
        assert res.status_code == status, (res.status_code, res.text[:200])
        if status == 200:
            return res.json()

    first = dict(original["pages"][1], title="Editorial A")
    second = dict(original["pages"][2], title="Editorial B")
    change(viewer, base, 403, action="save", page=first)
    a = change(editor, base, action="save", page=first)
    assert a["pages"][2] == original["pages"][2]
    change(editor, base, 409, action="save", page=second)
    both = change(root, base, action="save", page=second, allow_rebase=True)
    assert both["pages"][1]["title"] == "Editorial A"
    assert both["pages"][2]["title"] == "Editorial B"
    change(editor, base, 409, action="save", page=first, allow_rebase=True)
    v = both["version"]
    change(editor, v, 422, action="batch", command="move", ids=[2, 3], parent=4)
    change(viewer, v, 403, action="batch", command="trash", ids=[2, 3])
    assert root.get(snapshot).json() == both
    trashed = change(root, v, action="batch", command="trash", ids=[2, 3])
    assert all(p["deleted"] for p in trashed["pages"] if p["id"] in [2, 3, 4])
    change(editor, v, 409, action="batch", command="restore", ids=[2, 3])
    restored = change(editor, v+1, action="batch", command="restore", ids=[2, 3])
    assert restored["pages"] == both["pages"]
    hidden = change(editor, v+2, action="batch", command="unpublish", ids=[2, 3])
    assert not any(p["published"] for p in hidden["pages"] if p["id"] in [2, 3])
    assert requests.get(BASE + "/routes/pines").status_code == 404
    shown = change(root, v+3, action="batch", command="publish", ids=[2, 3])
    assert requests.get(BASE + "/routes/pines").ok
    extra = dict(first, id=6, slug="new", title="New")
    created = change(editor, shown["version"], action="save", page=extra)
    assert created["pages"][-1] == extra
    original["version"] = created["version"]
    assert root.post(snapshot, json=original).ok


def run(root):
    url = BASE + "/admin/site"
    assert requests.get(url).status_code == 401
    site = root.get(url).json()
    viewer = login(action(root, "create", name="reader", role="viewer")["key"])
    editor = login(action(root, "create", name="writer", role="editor")["key"])
    resource_writes(root, editor, viewer)
    site = root.get(url).json()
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
    extras(root, editor)
    action(root, "revoke", name="writer")
    assert editor.get(url).status_code == 401


def main():
    subprocess.run(["cargo", "build", "--locked"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        for file in ("setup.sh", "demo.json"):
            shutil.copy(ROOT / file, folder)
        subprocess.run(["sh", "setup.sh"], cwd=tmp, check=True)
        mount = folder / "mount"
        mount.mkdir()
        (mount / "test.txt").write_text("mount")
        env = os.environ.copy()
        env["TERRA_MEDIA_MOUNT"] = str(mount)
        env["TERRA_DATABASE_URL"] = env.get("TERRA_TEST_DATABASE_URL", "sqlite://storage/terra.sqlite?mode=rwc")
        for first in (True, False):
            proc = subprocess.Popen(
                [ROOT / "target/debug/terra-cms", "serve", "--port", str(PORT)],
                cwd=tmp, stdout=subprocess.DEVNULL, env=env,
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
                    root = login((folder / "storage/admin.key").read_text().strip())
                    import_check(root, folder)
                    run(root)
                else:
                    assert requests.get(BASE + "/about").text.endswith("О проекте!HOOK")
            finally:
                proc.terminate()
                proc.wait(timeout=10)
    print("Terra HTTP smoke OK")


if __name__ == "__main__":
    main()
