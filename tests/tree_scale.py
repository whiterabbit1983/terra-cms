"""Reviewed subtree mutations on disposable SQLite sites, Linux release build."""

import argparse
import hashlib
import json
import tempfile
import threading
import time
from pathlib import Path

import requests
from grid_scale import binary as release_binary
from grid_scale import login, seed, serve
from mixed import guard, kb


def trial(folder, n):
    assert kb("/proc/meminfo", "MemAvailable") > n * 5 + 1000000
    seed(folder, n)
    children = []

    def monitor(p):
        children.append(p)
        threading.Thread(target=guard, args=(p,), daemon=True).start()

    with serve(folder, binary=binary, startup_attempts=1500, on_start=monitor) as base:
        owner = login(base, (folder / "storage/admin.key").read_text().strip())
        api = base + "/admin/v1/"
        version = 1
        timings = {}

        def post(path, data):
            start = time.perf_counter()
            result = owner.post(
                api + path, json={"version": version} | data, timeout=60
            )
            elapsed = round((time.perf_counter() - start) * 1000, 2)
            result.raise_for_status()
            return result.json(), elapsed

        def grid(action, root, **options):
            nonlocal version
            body = {
                "ids": [root],
                "compact": True,
                "change": {"action": action} | options,
            }
            plan, t = post("grid", body)
            assert {p["id"] for p in plan["changes"]} == set(range(n + 1, n + 202))
            v, t2 = post("grid", body | {"approval": plan["approval"]})
            assert v == version + 1
            version = v
            timings.setdefault(action, []).append([t, t2])

        def trash():
            nonlocal version
            _result, t = post(
                "pages", {"ids": [n + 1], "action": "batch", "command": "trash"}
            )
            timings.setdefault("trash", []).append(t)
            version += 1
            assert post("trash", {})[0]["total"] == 201

        def check(active):
            r = requests.get(base + "/p2-copy/p102", timeout=30)
            assert r.status_code == (200 if active else 404)
            if active:
                assert "Body 102." in r.text

        for _ in range(3):
            grid(
                "copy",
                2,
                parent=1,
                suffix="-copy",
                descendants=list(range(102, 20102, 100)),
                preserve=True,
            )
            check(True)
            for offset in (0, 100):
                ids, t = post("descendants", {"id": n + 1, "offset": offset})
                assert ids["ids"] == list(range(n + 2 + offset, n + 102 + offset))
                timings.setdefault("descendants", []).append(t)
            trash()
            check(False)
            grid("restore", n + 1)
            check(True)
            trash()
            grid("purge", n + 1)
            check(False)
            assert post("trash", {})[0]["total"] == 0
        assert post("table", {})[0]["total"] == n
        peak = kb(f"/proc/{children[0].pid}/status", "VmHWM")
    with serve(
        folder,
        binary=binary,
        startup_attempts=1500,
        extra={"TERRA_SCHEMA_MODE": "check"},
    ) as base:
        check(False)
        assert "Body 102." in requests.get(base + "/p2/p102", timeout=30).text
    return {"pages": n, "ms": timings, "peak_kib": peak}


parser = argparse.ArgumentParser()
parser.add_argument("--output", type=Path, required=True)
parser.add_argument("--binary", type=Path, default=release_binary)
args = parser.parse_args()
binary = args.binary.resolve(strict=True)
results = []
for n in [20101, 100000]:
    with tempfile.TemporaryDirectory() as work:
        results.append(trial(Path(work), n))
args.output.write_text(
    json.dumps(
        {"sha256": hashlib.sha256(binary.read_bytes()).hexdigest(), "results": results},
        indent=2,
    )
    + "\n"
)
print("Subtree cycles and strict restarts OK")
