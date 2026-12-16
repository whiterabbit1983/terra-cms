"""Linux loopback mixed read, search and paired stale-write workload."""

import argparse
import hashlib
import json
import math
import statistics
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import requests
from mixed import binary, guard, kb, login, seed, serve

parser = argparse.ArgumentParser()
parser.add_argument("--seconds", type=int, choices=[10, 120], default=120)
parser.add_argument("--output", type=Path, required=True)
args = parser.parse_args()


def stats(values):
    values = sorted(values)
    return {
        "n": len(values),
        "median": round(statistics.median(values), 2),
        "p95": round(values[math.ceil(0.95 * len(values)) - 1], 2),
        "p99": round(values[math.ceil(0.99 * len(values)) - 1], 2),
        "maximum": round(values[-1], 2),
    }


with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    assert kb("/proc/meminfo", "MemAvailable") > 1600000
    seed(folder, 12000)
    path = folder / "storage/site.json"
    site = json.loads(path.read_text())
    site["templates"]["Lookup"] = "[[Search? &mode=`stem`]]"
    site["pages"][0]["template"] = "Lookup"
    for i in [102, 103, 104]:
        site["pages"][i - 1]["content"] = "turtles swimming"
    site["pages"][101]["audience"] = ["*"]
    site["pages"][102]["start"] = 2100000000
    path.write_text(json.dumps(site))
    del site
    children = []

    def monitor(p):
        children.append(p)
        threading.Thread(target=guard, args=(p,), daemon=True).start()

    with serve(
        folder, binary=binary, on_start=monitor, extra={"TERRA_SEARCH_WARM": "1"}
    ) as base:
        clients = [
            login(base, (folder / "storage/admin.key").read_text().strip())
            for _ in range(2)
        ]
        api = base + "/admin/v1/"
        start = time.perf_counter()

        def visit(worker):
            out = []
            with requests.Session() as session:
                while time.perf_counter() < start + args.seconds:
                    i = len(out)
                    key = 12000 - 10 - (worker + i * 4) % 1000 * 10
                    url = [
                        f"/p{2 + (key - 102) % 100}/p{key}?verify=1",
                        "/?q=turtle",
                        "/p2/p102",
                        "/p3/p103",
                    ][worker]
                    begin = time.perf_counter()
                    r = session.get(base + url, timeout=30, allow_redirects=False)
                    out.append(1000 * (time.perf_counter() - begin))
                    assert r.status_code == [200, 200, 401, 404][worker], (
                        url,
                        r.status_code,
                    )
                    if worker == 0:
                        assert f"Body {key} " + "x" * 6144 in r.text
                    elif worker == 1:
                        assert (
                            "/p4/p104" in r.text
                            and "/p2/p102" not in r.text
                            and "/p3/p103" not in r.text
                        )
                    else:
                        assert "turtles" not in r.text
                    time.sleep(0.025)
            return stats(out)

        edits = []
        with ThreadPoolExecutor(max_workers=6) as pool:
            reads = [pool.submit(visit, i) for i in range(4)]
            for version in range(1, args.seconds // 5 + 1):
                time.sleep(max(0, start + 5 * (version - 1) - time.perf_counter()))
                p = clients[0].get(api + "pages/12000", timeout=10).json()["page"]
                patch = {
                    k: p[k]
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

                def update(i, version=version, patch=patch):
                    marker = f"revision {version} client {i}"
                    t = time.perf_counter()
                    r = clients[i].post(
                        api + "document",
                        json={
                            "version": version,
                            "id": 12000,
                            "patch": patch
                            | {
                                "section": "document",
                                "content": marker + " " + "y" * 6144,
                            },
                        },
                        timeout=30,
                    )
                    return r.status_code, marker, 1000 * (time.perf_counter() - t)

                winner, loser = sorted(pool.map(update, [0, 1]))
                assert (winner[0], loser[0]) == (200, 409)
                edits.append(winner[2])
                assert winner[1] in requests.get(base + "/p100/p12000", timeout=10).text
            results = [f.result() for f in reads]
        report = {
            "sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "seconds": args.seconds,
            "pages": 12000,
            "ms": dict(
                zip(["render", "search", "private", "future"], results, strict=True)
            ),
            "commits_ms": stats(edits),
            "expected_conflicts": len(edits),
            "peak_kib": kb(f"/proc/{children[0].pid}/status", "VmHWM"),
        }
    with serve(
        folder,
        binary=binary,
        extra={"TERRA_SCHEMA_MODE": "check", "TERRA_SEARCH_WARM": "1"},
    ) as base:
        assert winner[1] in requests.get(base + "/p100/p12000", timeout=10).text
        assert "/p4/p104" in requests.get(base + "/?q=turtle", timeout=10).text
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(report)
