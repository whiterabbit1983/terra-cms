"""Check 256-row preview, atomic write and inverse on two disposable SQLite sites."""

import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

import requests
from replica import ROOT, serve

binary = ROOT / "target/release/terra-cms"


def seed(folder, count, table=False):
    pages = []
    for i in range(1, count + 1):
        parent = 0 if i == 1 else 1 if i <= 101 else 2 + (i - 102) % 100
        pages.append(
            {
                "id": i,
                "parent": parent,
                "slug": f"p{i}" if parent else "",
                "title": f"Resource {i}",
                "fields": {"price": str(i % 100)} if table else {},
                "menu": i <= 101,
                "published": True,
                "template": "Base",
                "content": f"Body {i}. Forest walks.",
            }
        )
    data = {
        "version": 1,
        "pages": pages,
        "chunks": {"Label": "Old"},
        "templates": {
            "Base": "[[$Label]] [[*title]] [[*content]] [[Breadcrumbs]] [[Search? &mode=`stem`]]"
        },
    }
    if table:
        data["variables"] = {
            "price": {"template": "", "fallback": "", "kind": "number", "options": []}
        }
    (folder / "demo.json").write_text(json.dumps(data))
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(
        ["sh", "setup.sh"], cwd=folder, check=True, stdout=subprocess.DEVNULL
    )


def login(base, password, status=204):
    client = requests.Session()
    api = base + "/admin/v1"

    def csrf():
        client.headers["X-CSRF-TOKEN"] = client.get(
            api + "/session", timeout=10
        ).json()["csrf"]

    csrf()
    response = client.post(api + "/login", json={"password": password}, timeout=10)
    assert response.status_code == status, response.status_code
    csrf()
    return client


def measure(base, client, count):
    ids = list(range(count - 255, count + 1))
    version = 1
    timings = []

    def post(data):
        start = time.perf_counter()
        response = client.post(base + "/admin/v1/grid", json=data, timeout=120)
        response.raise_for_status()
        result = response.json()
        return result, round(1000 * (time.perf_counter() - start), 2)

    for _ in range(3):
        sample = {}
        for name, change in [
            ("replace", {"action": "replace", "find": "Forest", "replace": "River"}),
            ("undo", {"action": "undo"}),
        ]:
            payload = {
                "ids": ids,
                "version": version,
                "change": change,
                "compact": True,
            }
            plan, sample[name + "_review_ms"] = post(payload)
            changes = plan["changes"]
            assert [row["id"] for row in changes] == ids
            for row in changes:
                values = [
                    f"Body {row['id']}. {word} walks." for word in ("Forest", "River")
                ]
                expected = {"content": values if name == "replace" else values[::-1]}
                if name == "undo":
                    i = row["id"]
                    expected["path"] = [f"/p{2 + (i - 102) % 100}/p{i}"] * 2
                assert row["changes"] == expected, row
            saved, sample[name + "_commit_ms"] = post(
                payload | {"approval": plan["approval"]}
            )
            version += 1
            assert saved == version
            for i in [ids[0] - 1, ids[0], ids[-1]]:
                parent = 2 + (i - 102) % 100
                term = "River" if i in ids and name == "replace" else "Forest"
                r = client.get(f"{base}/p{parent}/p{i}", timeout=30)
                assert r.ok and f"Body {i}. {term} walks." in r.text
        timings.append(sample)
    return timings


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    report = {
        "sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "batch": 256,
        "results": {},
    }
    for count in (10000, 100000):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            seed(folder, count)
            with serve(folder, binary=binary) as base:
                client = login(base, (folder / "storage/admin.key").read_text().strip())
                report["results"][str(count)] = measure(base, client, count)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
