"""Time authenticated library operations on an isolated release installation."""

import base64
import io
import json
import shutil
import subprocess
import tempfile
from pathlib import Path
from statistics import median
from time import perf_counter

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


def sample(width):
    img = Image.new("RGB", (width, width * 2 // 3))
    # Deterministic stripes and gradients, not production photographs.
    for y in range(img.height):
        img.paste((y % 256, (y // 16 * 79) % 256, (y // 3) % 256), (0, y, width, y + 1))
    out = io.BytesIO()
    img.save(out, "JPEG", quality=88)
    return out.getvalue()


def timed(fn):
    start = perf_counter()
    result = fn()
    return result, round(1000 * (perf_counter() - start), 2)


with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    subprocess.run(["sh", "setup.sh"], cwd=folder, check=True)
    password = (folder / "storage/admin.key").read_text().strip()
    with serve(folder, binary=ROOT / "target/release/terra-cms") as base:
        owner = login(password)

        def request(action, path="action", **args):
            response = owner.post(
                base + "/admin/" + path, json={"action": action, **args}, timeout=30
            )
            response.raise_for_status()
            return response.json()

        results = []
        for width in (480, 1200, 2400):
            raw = sample(width)
            encoded = base64.b64encode(raw).decode()
            uploads = []
            crops = []
            for rep in range(5):
                image_id, elapsed = timed(
                    lambda width=width, encoded=encoded: request(
                        "upload", name=f"sample-{width}.jpg", data=encoded
                    )
                )
                uploads.append(elapsed)
                _, elapsed = timed(
                    lambda image_id=image_id: request("crop", id=image_id, x=25, y=50)
                )
                crops.append(elapsed)
                url = f"{base}/media/{image_id}"
                assert requests.get(url, timeout=10).content == raw
                assert (
                    Image.open(
                        io.BytesIO(requests.get(url + "/crop/wide", timeout=10).content)
                    ).width
                    <= 960
                )
            results.append(
                {
                    "width": width,
                    "bytes": len(raw),
                    "upload_ms": uploads,
                    "crop_ms": crops,
                    "median_upload": median(uploads),
                    "median_crop": median(crops),
                }
            )
        files, listing = timed(lambda: request("media"))
        groups, duplicates = timed(lambda: request("duplicates", "media"))
        assert len(files) == 15 and sorted(map(len, groups["groups"])) == [5, 5, 5]
        print(
            "Media timing",
            json.dumps(
                {"runs": results, "list_ms": listing, "duplicates_ms": duplicates}
            ),
        )
