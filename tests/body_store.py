"""Cross-engine immutable large text, reader refresh and strict restart."""

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

import requests
from grid_scale import login
from replica import ROOT, serve

with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=work, check=True)
    env = {"TERRA_LAZY_WRITER": "1"}
    if url := os.environ.get("TERRA_TEST_DATABASE_URL"):
        env["TERRA_DATABASE_URL"] = url
    password = (folder / "storage/admin.key").read_text().strip()
    with serve(folder, extra=env) as base, serve(folder, True, extra=env) as replica:
        client = login(base, password)
        api = base + "/admin/v1"
        for marker in ["FIRST", "SECOND"]:
            item = client.get(api + "/pages/2", timeout=10).json()
            patch = {
                k: item["page"][k]
                for k in (
                    "parent",
                    "title",
                    "template",
                    "slug",
                    "menu",
                    "published",
                    "start",
                    "end",
                )
            }
            body = marker + " " + "рисунок " * 1400
            patch.update(section="document", content=body)
            response = client.post(
                api + "/document",
                json={"id": 2, "version": item["version"], "patch": patch},
                timeout=10,
            )
            response.raise_for_status()
            live = requests.get(base + "/about", timeout=10)
            assert marker.encode() in live.content
            assert (
                client.get(api + "/pages/2", timeout=10).json()["page"]["content"]
                == body
            )
            assert requests.get(replica + "/about", timeout=10).content == live.content
            assert (
                requests.get(replica + "/about?again", timeout=10).content
                == live.content
            )
    with serve(
        folder, extra=env | {"TERRA_SCHEMA_MODE": "check", "TERRA_LAZY_WRITER": "1"}
    ) as base:
        client = login(base, password)
        current = client.get(base + "/admin/v1/pages/2", timeout=10).json()
        assert current["page"]["content"] == body
        assert (
            client.get(base + "/admin/site", timeout=10).json()["pages"][1]["content"]
            == body
        )
        assert (
            client.post(
                base + "/admin/v1/table",
                json={"filter": {"body": True, "q": "SECOND"}},
                timeout=10,
            ).json()["total"]
            == 1
        )
        assert requests.get(base + "/about", timeout=10).content == live.content
    print("Externalized body, refresh and strict restart OK")
