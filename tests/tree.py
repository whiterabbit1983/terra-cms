"""Exercise Terra's administrative counterparts to the MODX processor run."""

import os
import shutil
import sqlite3
import subprocess
import tempfile
from pathlib import Path

from grid_scale import ROOT, login
from replica import serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    extra = {}
    if url := os.environ.get("TERRA_TEST_DATABASE_URL"):
        extra["TERRA_DATABASE_URL"] = url
    with serve(folder, extra=extra) as base:
        client = login(base, (folder / "storage/admin.key").read_text().strip())

        def snapshot():
            return client.get(base + "/admin/site", timeout=10).json()

        def post(path, body):
            r = client.post(base + "/admin/v1/" + path, json=body, timeout=10)
            assert r.status_code == 200, (r.status_code, r.text[:200])
            return r.json()

        def copy(ids, **opts):
            payload = {
                "version": snapshot()["version"],
                "ids": ids,
                "change": {"action": "copy", "parent": 1, "suffix": "-copy"} | opts,
            }
            plan = post("grid", payload)
            return post("grid", payload | {"approval": plan["approval"]})["pages"]

        pages = copy([2], preserve=True)
        assert pages[-1]["published"] and not pages[-1]["menu"]
        assert not copy([2], suffix="-draft")[-1]["published"]
        root = copy([3], descendants=[])
        assert len(root) == 8 and root[-1]["slug"] == "routes-copy"
        branch = copy([3], descendants=[4], suffix="-branch")
        assert len(branch) == 10 and branch[-1]["parent"] == branch[-2]["id"]
        assert copy([2], unique=True)[-1]["slug"] == "about-copy-2"
        assert copy([2], unique=True)[-1]["slug"] == "about-copy-3"
        page = snapshot()["pages"][2]
        page["content"] = (
            "[go](/routes/pines?q=1#x) [outside](/about) `[code](/routes/pines)`"
        )
        post(
            "pages", {"version": snapshot()["version"], "action": "save", "page": page}
        )
        mapped = copy([3], suffix="-links", rewrite=True)
        assert (
            mapped[-2]["content"]
            == "[go](/routes-links/pines?q=1#x) [outside](/about) `[code](/routes/pines)`"
        )

        def batch(command, ids):
            post(
                "pages",
                {
                    "version": snapshot()["version"],
                    "action": "batch",
                    "ids": ids,
                    "command": command,
                },
            )

        def descendants():
            return post("descendants", {"id": 1, "version": snapshot()["version"]})[
                "ids"
            ]

        assert {3, 4} <= set(descendants())
        batch("trash", [3])

        def trash(**filters):
            return post("trash", {"version": snapshot()["version"]} | filters)

        assert trash()["total"] == 2
        version = snapshot()["version"]
        editor_key = client.post(
            base + "/admin/action",
            json={"action": "create", "name": "tree_editor", "role": "editor"},
            timeout=10,
        ).json()["key"]
        editor = login(base, editor_key)
        for endpoint in ("trash", "descendants", "references"):
            assert (
                editor.post(
                    base + "/admin/v1/" + endpoint,
                    json={"version": version}
                    | ({} if endpoint == "trash" else {"id": 1}),
                    timeout=10,
                ).status_code
                == 403
            )
        assert (
            client.post(
                base + "/admin/v1/grid",
                json={
                    "version": version,
                    "ids": [4],
                    "change": {"action": "restore", "only": True},
                },
                timeout=10,
            ).status_code
            == 422
        )
        assert (
            client.post(
                base + "/admin/v1/grid",
                json={"version": version, "ids": [2], "change": {"action": "purge"}},
                timeout=10,
            ).status_code
            == 422
        )
        assert trash(q="#4", parent=3)["rows"][0]["id"] == 4
        assert "content" not in trash(q="PINES")["rows"][0]

        def reviewed(ids, action, **options):
            data = {
                "version": snapshot()["version"],
                "ids": ids,
                "change": {"action": action} | options,
                "compact": True,
            }
            plan = post("grid", data)
            assert (
                post("grid", data | {"approval": plan["approval"]})
                == data["version"] + 1
            )

        reviewed([3], "restore", only=True)
        assert trash()["total"] == 1
        reviewed([4], "restore")
        batch("trash", [3])
        reviewed([3], "restore")
        assert not trash()["total"]
        batch("trash", [3])
        data = {
            "version": snapshot()["version"],
            "ids": [3],
            "change": {"action": "purge"},
        }
        assert {p["id"] for p in post("grid", data)["changes"]} == {3, 4}
        assert (
            client.post(
                base + "/admin/v1/grid", json=data | {"approval": "bad"}, timeout=10
            ).status_code
            == 409
        )
        assert trash()["total"] == 2
        reviewed([3], "purge")
        assert not {p["id"] for p in snapshot()["pages"]} & {3, 4}
        assert not {3, 4} & set(descendants())
        refs = post("references", {"version": snapshot()["version"], "id": 2})
        assert "page:13" in refs["rows"]
        site = snapshot()
        site["templates"]["Base"] += "[[Blocks? &field=`story`]]"
        site["variables"]["story"] = {
            "kind": "blocks",
            "options": [],
            "template": "",
            "fallback": "",
        }
        site["block_library"] = {
            "Promo": {"field": "story", "data": '[{"type":"paragraph","text":"old"}]'}
        }
        site["pages"][1]["fields"]["story"] = '[{"type":"@shared","name":"Promo"}]'
        client.post(base + "/admin/site", json=site, timeout=10).raise_for_status()
        change = {
            "version": snapshot()["version"],
            "name": "Promo",
            "field": "story",
            "data": '[{"type":"paragraph","text":"New promo"}]',
        }
        plan = post("shared", change)
        assert plan["direct"] == 1
        assert (
            client.post(
                base + "/admin/v1/shared", json=change | {"approval": "bad"}, timeout=10
            ).status_code
            == 409
        )
        post("shared", change | {"approval": plan["approval"]})
        assert "New promo" in client.get(base + "/about", timeout=10).text
        assert (
            client.post(base + "/admin/v1/shared", json=change, timeout=10).status_code
            == 409
        )
    if not extra:
        # Keep the row count unchanged: bootstrap must verify actual parent edges.
        with sqlite3.connect(folder / "storage/terra.sqlite") as db:
            db.execute("UPDATE tree_parents SET parent=0 WHERE id=2")
        with serve(folder, extra={"TERRA_SCHEMA_MODE": "check"}) as base:
            client = login(base, (folder / "storage/admin.key").read_text().strip())
            assert 2 in descendants()
print("Reviewed tree changes OK")
