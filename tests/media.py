"""Media workflows on a separate temporary site."""

import base64
import io
import json
import os
import shutil
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import requests
from PIL import Image
from replica import ROOT, serve


def login(password):
    client = requests.Session()
    api = base + "/admin/v1"

    def csrf():
        client.headers["X-CSRF-TOKEN"] = client.get(
            api + "/session", timeout=10
        ).json()["csrf"]

    csrf()
    client.post(
        api + "/login", json={"password": password}, timeout=10
    ).raise_for_status()
    csrf()
    return client


with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    password = (folder / "storage/admin.key").read_text().strip()
    extra = {}
    if url := os.environ.get("TERRA_TEST_DATABASE_URL"):
        extra["TERRA_DATABASE_URL"] = url
    previous = os.environ.get("TERRA_TEST_MEDIA_PREVIOUS")
    if previous and extra:
        raise ValueError("Upgrade test requires disposable SQLite")
    first_binary = (
        Path(previous).resolve() if previous else ROOT / "target/debug/terra-cms"
    )
    with serve(folder, extra=extra, binary=first_binary) as base:
        owner = login(password)

        def post(data, status=200, client=None, route="media"):
            r = (client or owner).post(base + "/admin/" + route, json=data, timeout=15)
            assert r.status_code == status, (
                data.get("action"),
                r.status_code,
                r.text[:200],
            )
            if status == 200:
                return r.json()

        def action(op, **args):
            return post({"action": op, **args}, route="action")

        def command(op, status=200, **args):
            return post({"action": op, **args}, status)

        editor = login(action("create", name="writer", role="editor")["key"])
        post({"action": "create", "path": "Studio"}, 403, editor)
        for path in ["a/b", "..", "/bad", "a/../b", " "]:
            command("create", 422, path=path)
        command("create", path="Studio")
        command("create", path="Studio/Кружки")
        command("remove", 409, path="Studio")
        assert command("folders") == ["Studio", "Studio/Кружки"]

        def png(color):
            out = io.BytesIO()
            Image.new("RGB", (120, 80), color).save(out, "PNG")
            return base64.b64encode(out.getvalue()).decode()

        data = png("red")
        ids = [action("upload", name=f"test{i}.png", data=data) for i in range(2)]
        first = action("media_page", limit=1)
        assert first["more"] and first["items"][0]["id"] == ids[1]
        assert action("media_page", limit=1, before=ids[1])["items"][0]["id"] == ids[0]
        assert action("media_page", limit=10, q="TEST0")["items"][0]["id"] == ids[0]
        post({"action": "media_page", "limit": 101}, 400, route="action")
        url = base + "/media/" + str(ids[0])
        command("move", 409, ids=[ids[0], 9999], folder="Studio")
        assert not any(m["folder"] for m in action("media"))
        command("move", ids=ids, folder="Studio/Кружки")
        command("remove", 409, path="Studio/Кружки")
        assert all(m["folder"] == "Studio/Кружки" for m in action("media"))
        assert requests.get(url, timeout=5).content == base64.b64decode(data)
        for tags in [["Tea", "tea"], ["a,b"], ["bad:"], ["x" * 81]]:
            command("tags", 422, ids=ids, tags=tags)
        command("tags", ids=ids, tags=["цвет:красный", "tea"])
        assert all(m["tags"] == ["цвет:красный", "tea"] for m in action("media"))
        assert all(m["mime"] == "image/png" for m in action("media"))
        command("metadata", ids=ids, caption="Cup", alt="Red cup", credit="Photo")
        command("metadata", ids=ids, caption="New")
        command("metadata", 409, ids=[ids[0], 99999], credit="Lost")
        command("metadata", 422, ids=ids, alt="a" * 513)
        assert all(
            m["credit"] == "Photo" and m["caption"] == "New" and m["alt"] == "Red cup"
            for m in action("media")
        )
        optim = requests.get(url + "/optimized", timeout=10)
        assert optim.headers["content-type"] == "image/webp" and len(
            optim.content
        ) < len(base64.b64decode(data))
        assert Image.open(io.BytesIO(optim.content)).size == (120, 80)
        gif = io.BytesIO()
        Image.new("RGB", (4, 3), "green").save(gif, "GIF")
        gif_id = action(
            "upload", name="dot.gif", data=base64.b64encode(gif.getvalue()).decode()
        )
        assert (
            requests.get(base + f"/media/{gif_id}/optimized", timeout=5).content
            == gif.getvalue()
        )
        site = owner.get(base + "/admin/site", timeout=10).json()
        site["templates"]["Base"] += "[[Blocks? &field=`photos`]]"
        site["variables"]["photos"] = {
            "kind": "blocks",
            "options": [],
            "template": "Base",
            "fallback": "",
        }
        image = {
            "type": "image",
            "photo": "/media/" + str(ids[0]),
            "alt": "A < B",
            "widths": "120",
        }
        site["pages"][0]["fields"]["photos"] = json.dumps([image])
        site["version"] = post(site, route="site")
        html = requests.get(base + "/", timeout=10).text
        assert "/webp/120 120w" in html and "A &lt; B" in html
        for bad in ["120,120", "100,50", "1441", "x", "0"]:
            site["pages"][0]["fields"]["photos"] = json.dumps(
                [{**image, "widths": bad}]
            )
            post(site, 422, route="site")
        assert command("duplicates") == {"groups": [ids], "more": False}
        post({"action": "duplicates"}, 403, editor)
        image_id = ids[0]
        action("crop", id=image_id, x=40, y=50)
        new = png("blue")
        args = {"id": image_id, "data": new}
        post({"action": "replace", **args}, 403, editor)
        command(
            "replace", 422, id=image_id, data=base64.b64encode(gif.getvalue()).decode()
        )
        post({"action": "history", "id": image_id}, 403, editor)
        assert not command("history", id=image_id)
        plan = command("replace", **args)
        assert requests.get(url, timeout=10).content == base64.b64decode(data)
        command(
            "replace", 409, id=image_id, data=png("yellow"), approval=plan["approval"]
        )
        command("replace", **args, approval=plan["approval"])
        assert requests.get(url, timeout=10).content == base64.b64decode(new)
        for suffix in [
            "/optimized",
            "/thumb",
            "/crop/wide",
            "/crop/square",
            "/webp/120",
        ]:
            assert Image.open(
                io.BytesIO(requests.get(url + suffix, timeout=10).content)
            ).convert("RGB").getpixel((0, 0)) == (0, 0, 255)
        assert not command("duplicates")["groups"]
        current = next(m for m in action("media") if m["id"] == image_id)
        assert (
            current["folder"] == "Studio/Кружки"
            and current["alt"] == "Red cup"
            and current["x"] == 40
        )
        stale = command("replace", id=image_id, data=data)
        action("crop", id=image_id, x=20, y=20)
        command("replace", 409, id=image_id, data=data, approval=stale["approval"])
        smaller = io.BytesIO()
        Image.new("RGB", (20, 20), "yellow").save(smaller, "PNG")
        command(
            "replace",
            409,
            id=image_id,
            data=base64.b64encode(smaller.getvalue()).decode(),
        )
    # The previous executable may already support deduplicated archives.
    inline = False
    if previous:
        with sqlite3.connect(folder / "storage/terra.sqlite") as db:
            inline = not db.execute(
                "SELECT 1 FROM sqlite_master WHERE type='table' AND name='media_blobs'"
            ).fetchone()
    with serve(folder, extra=extra) as base:
        owner = login(password)
        assert requests.get(
            base + f"/media/{image_id}", timeout=10
        ).content == base64.b64decode(new)
        assert all(
            m["caption"] == "New" and m["tags"]
            for m in action("media")
            if m["id"] in ids
        )
        history = command("history", id=image_id)
        assert (
            len(history) == 1
            and history[0]["checksum"] == plan["before"]
            and "bytes" not in history[0]
        )
        assert "Studio/Кружки" in command("folders")
        recovery = {"id": image_id, "revision": 1}
        command("restore", 404, id=image_id, revision=9)
        review = command("restore", **recovery)
        command("restore", 409, **recovery, approval=plan["approval"])
        command("restore", **recovery, approval=review["approval"])
        assert requests.get(
            base + f"/media/{image_id}", timeout=10
        ).content == base64.b64decode(data)
        assert len(command("history", id=image_id)) == 2
        command("replace", 409, **args, approval=plan["approval"])
        repeat = command("replace", **args)
        command("replace", **args, approval=repeat["approval"])
        if not os.environ.get("TERRA_TEST_DATABASE_URL"):
            with sqlite3.connect(folder / "storage/terra.sqlite") as db:
                assert db.execute("SELECT COUNT(*) FROM media_blobs").fetchone() == (2,)
                assert db.execute(
                    "SELECT COUNT(*),SUM(length(bytes)) FROM media_history"
                ).fetchone() == (3, len(base64.b64decode(data)) if inline else 0)
        action("delete", id=ids[1])
        command("move", ids=[image_id], folder="")
        command("remove", path="Studio/Кружки")
        command("remove", path="Studio")
        assert command("folders") == []
        assert (
            requests.get(base + f"/media/{ids[1]}/optimized", timeout=10).status_code
            == 404
        )
    with serve(folder, extra=extra | {"TERRA_MEDIA_KEEP": "1"}) as base:
        owner = login(password)
        restore = command("restore", id=image_id, revision=3)
        command("restore", id=image_id, revision=3, approval=restore["approval"])
        assert [x["revision"] for x in command("history", id=image_id)] == [4]
        command("restore", 404, id=image_id, revision=1)
        assert command("restore", id=image_id, revision=4)["after"] == plan["after"]
        if not os.environ.get("TERRA_TEST_DATABASE_URL"):
            with sqlite3.connect(folder / "storage/terra.sqlite") as db:
                assert db.execute("SELECT COUNT(*) FROM media_blobs").fetchone() == (1,)
print("Media OK")
