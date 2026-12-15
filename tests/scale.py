"""Loopback-only benchmark. Uses a fresh SQLite site; never reads the project .env."""

import argparse
import concurrent.futures
import json
import math
import os
import shutil
import socket
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import requests

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--binary", type=Path, default=ROOT / "target/debug/terra-cms")
parser.add_argument("--count", type=int, default=10000)
parser.add_argument(
    "--race", action="store_true", help="Race two edits of one revision"
)
parser.add_argument(
    "--seconds",
    type=int,
    default=0,
    help="Sustained reader and editor phase (0 disables)",
)
args = parser.parse_args()
assert 0 <= args.seconds <= 3600
assert 1000 <= args.count <= 100000
report = {"resources": args.count}
clock = time.perf_counter


def measure(label, function, count=1, concurrency=1):
    def one(i):
        start = clock()
        function(i)
        return (clock() - start) * 1000

    with concurrent.futures.ThreadPoolExecutor(concurrency) as pool:
        timings = sorted(pool.map(one, range(count)))
    report[label] = {
        "n": count,
        "clients": concurrency,
        "median_ms": round(statistics.median(timings), 2),
        "p95_ms": round(timings[math.ceil(0.95 * count) - 1], 2),
    }


def sustained(admin, api, url, marker):
    """Eight persistent clients, one independent writer, no retries."""
    start = clock()
    deadline = start + args.seconds

    def read(client):
        samples = []
        with requests.Session() as session:
            while clock() < deadline:
                target = args.count - 1 - (client * 8 + len(samples) % 8)
                parent = 2 + (target - 102) % 100
                before = clock()
                response = session.get(f"{url}/p{parent}/p{target}", timeout=30)
                response.raise_for_status()
                assert f"{marker} Resource {target}" in response.text
                samples.append((clock() - before) * 1000)
                time.sleep(0.02)
        return samples

    def write():
        samples = []
        while clock() < deadline:
            target = args.count
            t0 = clock()
            entry = admin.get(f"{api}/pages/{target}", timeout=30).json()
            value = f"Revision marker {len(samples)}."
            entry["page"]["content"] = value
            res = admin.post(
                api + "/pages", json=entry | {"action": "save"}, timeout=120
            )
            res.raise_for_status()
            assert res.json() == entry["version"] + 1
            samples.append(round((clock() - t0) * 1000, 2))
            parent = 2 + (target - 102) % 100
            assert value in requests.get(f"{url}/p{parent}/p{target}", timeout=30).text
            time.sleep(max(0, min(10, deadline - clock())))
        return samples

    with concurrent.futures.ThreadPoolExecutor(9) as pool:
        future = pool.submit(write)
        batches = list(pool.map(read, range(8)))
        edits = future.result()
    elapsed = clock() - start
    timings = sorted(t for batch in batches for t in batch)
    assert edits and all(batches)
    report["sustained"] = {
        "clients": 8,
        "seconds": round(elapsed, 2),
        "reads": len(timings),
        "requests_per_second": round(len(timings) / elapsed, 2),
        "median_ms": round(statistics.median(timings), 2),
        "p95_ms": round(timings[math.ceil(len(timings) * 0.95) - 1], 2),
        "p99_ms": round(timings[math.ceil(len(timings) * 0.99) - 1], 2),
        "max_ms": round(max(timings), 2),
        "edit_ms": edits,
    }


def seed(folder):
    pages = []
    for i in range(1, args.count + 1):
        parent = 0 if i == 1 else 1 if i <= 101 else 2 + (i - 102) % 100
        pages.append(
            {
                "id": i,
                "parent": parent,
                "slug": f"p{i}" if parent else "",
                "title": f"Resource {i}",
                "fields": {},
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
    (folder / "demo.json").write_text(json.dumps(data))
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(
        ["sh", "setup.sh"], cwd=folder, check=True, stdout=subprocess.DEVNULL
    )


def run(folder):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    url = f"http://127.0.0.1:{port}"
    env = {
        k: v
        for k, v in os.environ.items()
        if not k.startswith(("TERRA_", "APP_", "SESSION_"))
    }
    start = clock()
    proc = subprocess.Popen(
        [args.binary.resolve(), "serve", "--port", str(port)],
        cwd=folder,
        env=env,
        stdout=subprocess.DEVNULL,
    )
    try:
        admin = requests.Session()
        api = url + "/admin/v1"
        for _ in range(2400):
            if proc.poll() is not None:
                raise RuntimeError("Server exited")
            try:
                info = admin.get(api + "/session", timeout=10).json()
                break
            except requests.ConnectionError:
                time.sleep(0.05)
        else:
            raise TimeoutError("Startup")
        report["startup_ms"] = round((clock() - start) * 1000, 2)
        admin.headers.update({"X-CSRF-TOKEN": info["csrf"]})
        key = (folder / "storage/admin.key").read_text().strip()
        assert (
            admin.post(api + "/login", json={"password": key}, timeout=10).status_code
            == 204
        )
        admin.headers.update(
            {"X-CSRF-TOKEN": admin.get(api + "/session", timeout=10).json()["csrf"]}
        )

        def page(i, suffix="", marker="Old"):
            target = args.count - i
            parent = 2 + (target - 102) % 100
            reply = requests.get(f"{url}/p{parent}/p{target}{suffix}", timeout=120)
            assert reply.ok and f"{marker} Resource {target}" in reply.text, (
                reply.status_code
            )
            if suffix:
                assert "<article>" in reply.text

        def tree(i):
            response = admin.get(api + "/tree", params={"parent": 2 + i}, timeout=30)
            assert response.ok and response.json()["pages"]

        def update(_):
            endpoint = api + "/elements"
            record = admin.post(
                endpoint, json={"action": "read", "key": "chunks:Label"}, timeout=10
            ).json()
            result = admin.post(
                endpoint,
                json={
                    "action": "save",
                    "key": record["key"],
                    "version": record["version"],
                    "source": "New",
                },
                timeout=120,
            )
            assert result.ok, result.text[:100]

        measure("tree", tree, 10)
        measure("cold", page, 8)
        measure("warm", lambda i: page(0), 100, 8)
        measure("search_first", lambda i: page(0, "?q=walk"))
        measure("search_repeat", lambda i: page(0, "?q=walk"), 4)
        measure("element_write", update)
        measure("after_save", lambda i: page(0, marker="New"))
        if args.race:
            endpoint = api + "/elements"
            record = admin.post(
                endpoint, json={"action": "read", "key": "chunks:Label"}, timeout=10
            ).json()

            def save(label):
                response = requests.post(
                    endpoint,
                    cookies=admin.cookies.copy(),
                    headers={"X-CSRF-TOKEN": admin.headers["X-CSRF-TOKEN"]},
                    json={
                        "action": "save",
                        "key": record["key"],
                        "version": record["version"],
                        "source": label,
                    },
                    timeout=120,
                )
                return response.status_code, label

            start_race = clock()
            with concurrent.futures.ThreadPoolExecutor(2) as pool:
                results = sorted(pool.map(save, ("First", "Second")))
            report["race_ms"] = round((clock() - start_race) * 1000, 2)
            report["statuses"] = [code for code, _ in results]
            assert report["statuses"] == [200, 409], results
            page(0, marker=results[0][1])
        if args.seconds:
            sustained(admin, api, url, results[0][1] if args.race else "New")
        status = Path(f"/proc/{proc.pid}/status")
        if status.exists():
            report["peak_rss_kib"] = int(
                status.read_text().split("VmHWM:")[1].split()[0]
            )
        print(json.dumps(report, indent=2))
    finally:
        proc.terminate()
        proc.wait(timeout=30)


with tempfile.TemporaryDirectory() as work:
    seed(Path(work))
    run(Path(work))
