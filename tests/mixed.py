"""Sustained Linux read/write trial with externalized sources. No production database or server."""

import argparse
import hashlib
import json
import math
import shutil
import statistics
import subprocess
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import requests
from grid_scale import ROOT, binary, login
from replica import serve


def seed(folder, n):
    # Stream to disk so the Python fixture does not hold a million dictionaries.
    with (folder / "demo.json").open("w") as file:
        file.write(
            '{"version":1,"chunks":{},"templates":{"Base":"[[*title]] [[*content]]"},"pages":['
        )
        for i in range(1, n + 1):
            if i > 1:
                file.write(",")
            parent = 0 if i == 1 else 1 if i <= 101 else 2 + (i - 102) % 100
            slug = f"p{i}" if parent else ""
            suffix = "x" * 6144 if i % 10 == 0 else ""
            file.write(
                f'{{"id":{i},"parent":{parent},"slug":"{slug}","title":"Resource {i}","published":true,"menu":false,"template":"Base","content":"Body {i} {suffix}","fields":{{}}}}'
            )
        file.write("]}")
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(
        ["sh", "setup.sh"], cwd=folder, check=True, stdout=subprocess.DEVNULL
    )


def kb(path, key):
    return next(
        int(line.split()[1])
        for line in Path(path).read_text().splitlines()
        if line.startswith(key + ":")
    )


def guard(proc):
    while proc.poll() is None:
        if kb("/proc/meminfo", "MemAvailable") < 800000:
            proc.kill()
            print(
                "Experiment stopped: keep memory available for other users", flush=True
            )
            return
        time.sleep(0.1)


def run(n, folder, seconds):
    seed(folder, n)
    assert kb("/proc/meminfo", "MemAvailable") > n * 2 + 800000, (
        "Insufficient memory for isolated trial"
    )
    children = []

    def monitor(proc):
        children.append(proc)
        threading.Thread(target=guard, args=(proc,), daemon=True).start()

    started = time.perf_counter()
    with serve(
        folder,
        binary=binary,
        startup_attempts=3000,
        startup_timeout=90,
        on_start=monitor,
    ) as base:
        startup = round(time.perf_counter() - started, 2)
        owner = login(base, (folder / "storage/admin.key").read_text().strip())
        api = base + "/admin/v1/"

        def table():
            r = owner.post(api + "table", json={"offset": n - 25}, timeout=60)
            r.raise_for_status()
            data = r.json()
            assert data["total"] == n and [p["id"] for p in data["pages"]] == list(
                range(n - 24, n + 1)
            )

        table()

        started = time.perf_counter()
        end = started + seconds

        def visit(worker):
            timings = []
            with requests.Session() as client:
                while time.perf_counter() < end:
                    i = len(timings)
                    key = n - 10 - (worker + i * 4) % 1000 * 10
                    suffix = "?check=1" if i % 2 else ""
                    begin = time.perf_counter()
                    response = client.get(
                        base + f"/p{2 + (key - 102) % 100}/p{key}{suffix}", timeout=60
                    )
                    timings.append(1000 * (time.perf_counter() - begin))
                    assert (
                        response.status_code == 200
                        and f"Body {key} " + "x" * 6144 in response.text
                    )
                    time.sleep(0.015)
            return timings

        edits = []
        with ThreadPoolExecutor(max_workers=4) as pool:
            clients = [pool.submit(visit, i) for i in range(4)]
            for version in range(1, seconds // 5 + 1):
                time.sleep(max(0, started + 5 * (version - 1) - time.perf_counter()))
                item = owner.get(api + f"pages/{n}", timeout=60).json()
                assert item["version"] == version
                fields = {
                    k: item["page"][k]
                    for k in (
                        "parent",
                        "title",
                        "template",
                        "slug",
                        "published",
                        "menu",
                        "start",
                        "end",
                    )
                }
                marker = f"Saved revision {version + 1}"
                fields.update(content=marker + " " + "y" * 6144, section="document")
                begin = time.perf_counter()
                response = owner.post(
                    api + "document",
                    json={"version": version, "id": n, "patch": fields},
                    timeout=60,
                )
                edits.append(round(1000 * (time.perf_counter() - begin), 2))
                assert response.json() == version + 1
                url = base + f"/p{2 + (n - 102) % 100}/p{n}"
                assert marker in requests.get(url, timeout=60).text
            times = sorted(value for future in clients for value in future.result())
        table()
        peak = kb(f"/proc/{children[0].pid}/status", "VmHWM")
    elapsed = round(time.perf_counter() - started, 2)
    with serve(
        folder,
        binary=binary,
        extra={"TERRA_LAZY_WRITER": "1", "TERRA_SCHEMA_MODE": "check"},
        startup_attempts=600,
    ) as restarted:
        assert (
            marker
            in requests.get(
                restarted + f"/p{2 + (n - 102) % 100}/p{n}", timeout=60
            ).text
        )
        return {
            "seconds_including_shutdown": elapsed,
            "rows": n,
            "startup_seconds": startup,
            "read_count": len(times),
            "median_read_ms": round(statistics.median(times), 2),
            "p95_read_ms": round(times[math.ceil(len(times) * 0.95) - 1], 2),
            "p99_read_ms": round(times[math.ceil(len(times) * 0.99) - 1], 2),
            "max_read_ms": round(times[-1], 2),
            "text_commit_ms": edits,
            "writer_peak_kib": peak,
        }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--seconds", type=int, choices=[10, 120, 300], default=120)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        report = run(20000, Path(work), args.seconds)
    report["binary_sha256"] = hashlib.sha256(binary.read_bytes()).hexdigest()
    print(report)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
