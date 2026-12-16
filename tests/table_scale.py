"""Validate and time server paging, filters and conservative administrative writes."""

import argparse
import hashlib
import json
import resource
import tempfile
import time
from pathlib import Path

from grid_scale import binary, login, measure, seed
from replica import serve


def reads(client, base, count):
    samples = {}
    cases = [
        ("deep", {}, count - 25, count, list(range(count - 24, count + 1))),
        ("label", {"q": "resource 9876"}, 0, None, None),
        (
            "tv",
            {"tv": "price", "value": "17"},
            0,
            count // 100,
            list(range(17, 2517, 100)),
        ),
        (
            "sorted",
            {"sort": ["published", "-id"]},
            0,
            count,
            list(range(count, count - 25, -1)),
        ),
        (
            "combined",
            {"tv": "price", "value": "17", "parent": 17, "sort": ["-id"]},
            0,
            count // 100 - 1,
            list(range(count - 83, count - 2583, -100)),
        ),
    ]
    for key, criteria, offset, total, expected in cases:
        if expected is None:
            hits = [i for i in range(1, count + 1) if str(i).startswith("9876")]
            total, expected = len(hits), hits[:25]
        timings = []
        for _ in range(6):
            start = time.perf_counter()
            r = client.post(
                base + "/admin/v1/table",
                json={"filter": criteria, "offset": offset, "version": 1},
                timeout=90,
            )
            r.raise_for_status()
            data = r.json()
            timings.append(round((time.perf_counter() - start) * 1000, 2))
            assert data["total"] == total, (key, total, data["total"])
            assert [p["id"] for p in data["pages"]] == expected, key
            assert all("content" not in p and "fields" not in p for p in data["pages"])
        samples[key] = {"matches": total, "bytes": len(r.content), "ms": timings}
    return samples


parser = argparse.ArgumentParser()
parser.add_argument("--output", type=Path, required=True)
parser.add_argument("--binary", type=Path, default=binary)
args = parser.parse_args()
binary = args.binary.resolve()
report = {"sha256": hashlib.sha256(binary.read_bytes()).hexdigest(), "results": {}}
for size in [100000, 250000]:
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        seed(folder, size, table=True)
        with serve(folder, binary=binary, startup_attempts=600) as base:
            client = login(base, (folder / "storage/admin.key").read_text().strip())
            sample = {
                "reads": reads(client, base, size),
                "batch": measure(base, client, size),
            }
        sample["peak_child_kib"] = resource.getrusage(
            resource.RUSAGE_CHILDREN
        ).ru_maxrss
        report["results"][str(size)] = sample
        args.output.write_text(json.dumps(report, indent=2) + "\n")
