"""Checked public query benchmark on a disposable SQLite installation."""

import argparse
import hashlib
import json
import math
import shutil
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import requests
from replica import ROOT, serve

parser = argparse.ArgumentParser()
parser.add_argument("--binary", type=Path, default=ROOT / "target/release/terra-cms")
parser.add_argument("--count", type=int, default=10000)
parser.add_argument("--samples", type=int, default=30)
parser.add_argument("--output", type=Path, required=True)
args = parser.parse_args()
assert 1000 <= args.count <= 50000 and 5 <= args.samples <= 100
binary = args.binary.resolve()
report = {
    "sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
    "items": args.count,
    "samples": args.samples,
    "results": {},
}


def document(i, template, slug, fields):
    return {
        "id": i,
        "title": f"Page {i}",
        "slug": slug,
        "template": template,
        "content": "",
        "fields": fields,
        "menu": False,
        "published": True,
        "parent": 0 if i == 1 else 1,
    }


ids = list(range(10, 10 + args.count))


def amount(i):
    return i * 37 % 1000


def topic(i):
    return f"T{i % 10}"


def label(i):
    return f"L{i % 7}"


def score(i):
    return int(topic(i) == "T0") + int(label(i) == "L0")


def row(i):
    return f"{i};"


ordered = sorted(ids, key=lambda i: (amount(i), -i))
filtered = [i for i in ordered if topic(i) == "T0" and 200 <= amount(i) <= 800]
related = sorted((i for i in ids if score(i)), key=lambda i: (-score(i), i))
grouped = sorted(ids, key=lambda i: (topic(i), i))
standard = " &tpl=`ItemRow` &template=`Item` &parent=`1` &limit=`20` &paginate=`1`"
cases = [
    ("tree", "Resources", "", ids),
    ("numeric", "Resources", " &sort=`tv.price,-id`", ordered),
    ("groups", "Resources", " &group=`topic` &groupTpl=`Header`", grouped),
    ("similar", "Resources", " &similar=`topic,label`", related),
    ("catalog", "Catalog", " &sort=`tv.price,-id` &filters=`topic,price`", filtered),
]
pages = [document(1, "Item", "", {})]
templates = {"Item": "[[*title]]"}
for i, (name, tag, params, _) in enumerate(cases, 2):
    templates[name] = "[[" + tag + "?" + standard + params + "]]"
    pages.append(document(i, name, name, {"topic": "T0", "label": "L0"}))
for i in ids:
    pages.append(
        document(
            i,
            "Item",
            "p" + str(i),
            {"topic": topic(i), "label": label(i), "price": str(amount(i))},
        )
    )
data = {
    "version": 1,
    "pages": pages,
    "templates": templates,
    "chunks": {"ItemRow": "[[+id]];", "Header": "([[+group]])"},
    "variables": {
        "price": {"template": "", "kind": "number", "fallback": "0", "options": []},
        "topic": {
            "template": "",
            "kind": "select",
            "fallback": "",
            "options": [f"T{i}" for i in range(10)],
        },
        "label": {"template": "", "kind": "text", "fallback": "", "options": []},
    },
}
with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    (folder / "demo.json").write_text(json.dumps(data))
    shutil.copy(ROOT / "setup.sh", folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    with serve(folder, binary=binary) as base, requests.Session() as session:
        for name, _, _, expected in cases:
            samples = []
            for n in range(args.samples + 1):
                page = 1 + n % min(5, math.ceil(len(expected) / 20))
                params = {"page": page}
                if name == "catalog":
                    params.update(f1="T0", min=200, max=800)
                start = time.perf_counter()
                response = session.get(base + "/" + name, params=params, timeout=30)
                elapsed = (time.perf_counter() - start) * 1000
                response.raise_for_status()
                values = expected[(page - 1) * 20 : page * 20]
                text = ""
                previous = None
                for item in values:
                    if name == "groups" and topic(item) != previous:
                        previous = topic(item)
                        text += "(" + previous + ")"
                    text += row(item)
                body = response.content.decode().split("<nav")[0].split("</form>")[-1]
                assert text == body, (name, text, body[:180])
                if n:
                    samples.append(elapsed)
            report["results"][name] = {
                "matches": len(expected),
                "median_ms": round(statistics.median(samples), 2),
                "p95_ms": round(sorted(samples)[math.ceil(0.95 * len(samples)) - 1], 2),
            }
args.output.write_text(json.dumps(report, indent=2) + "\n")
print(report)
