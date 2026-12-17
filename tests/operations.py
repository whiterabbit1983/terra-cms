"""Promote a reviewed configuration and exercise a release slot on a disposable restore."""

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT, serve

BIN = ROOT / "target/release/terra-cms"
BACKUP = ROOT / "tests/reference/scripts/backup.py"
RELEASE = ROOT / "tests/reference/scripts/release.py"
STRICT = {"TERRA_SCHEMA_MODE": "check"}
ENV = {
    k: v
    for k, v in os.environ.items()
    if not k.startswith(("TERRA_", "APP_", "SESSION_"))
}


def run(folder, *cmd):
    return subprocess.run(
        cmd, cwd=folder, env=ENV, check=True, capture_output=True, timeout=60
    ).stdout


def setup(folder):
    folder.mkdir(exist_ok=True)
    for name in ("setup.sh", "demo.json"):
        shutil.copy(ROOT / name, folder)
    run(folder, "sh", "setup.sh")


def login(folder, base):
    client = requests.Session()
    api = base + "/admin/v1"

    def csrf():
        client.headers["X-CSRF-TOKEN"] = client.get(
            api + "/session", timeout=10
        ).json()["csrf"]

    csrf()
    client.post(
        api + "/login",
        json={"password": (folder / "storage/admin.key").read_text().strip()},
        timeout=10,
    ).raise_for_status()
    csrf()
    return client


def send(client, endpoint, **data):
    response = client.post(endpoint, json=data, timeout=20)
    response.raise_for_status()
    return response.json()


def verify_pages(base):
    response = requests.get(base + "/about", timeout=10)
    response.raise_for_status()
    assert "TARGET_CONTENT" in response.text and "PROMOTED_FOOTER" in response.text


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    dev, target, restored, slots = [
        root / n for n in ("dev", "target", "restored", "slots")
    ]
    setup(dev)
    setup(target)
    with serve(dev, binary=BIN) as origin:
        client = login(dev, origin)
        api = origin + "/admin/v1"
        footer = send(client, api + "/elements", action="read", key="chunks:Footer")
        send(
            client,
            api + "/config",
            version=footer["version"],
            changes=[
                {"key": "chunks:Footer", "source": "<footer>PROMOTED_FOOTER</footer>"},
                {"key": "settings:region", "source": "north"},
            ],
        )
        bundle = send(client, api + "/transfer", action="export")
        assert "pages" not in bundle
    pending = json.loads(run(target, BIN, "schema", "plan"))["steps"]
    assert (
        pending and json.loads(run(target, BIN, "schema", "apply"))["steps"] == pending
    )
    with serve(target, extra=STRICT, binary=BIN) as primary:
        client = login(target, primary)
        api = primary + "/admin/v1"
        pages = api + "/pages"
        config = api + "/transfer"
        item = client.get(pages + "/2", timeout=5).json()
        item["page"]["content"] = "TARGET_CONTENT"
        version = send(client, pages, **item, action="save")
        request = {"action": "merge", "bundle": bundle, "version": version}
        review = send(client, config, **request)
        assert "~ chunks:Footer" in review["plan"]
        assert "PROMOTED_FOOTER" not in requests.get(primary + "/about", timeout=5).text
        history = {"action": "history", "key": "chunks:Footer"}
        first = send(client, api + "/elements", **history)[0]["version"]
        forged = request | {
            "bundle": bundle | {"settings": {"region": "other"}},
            "approval": review["approval"],
        }
        assert client.post(config, json=forged, timeout=5).status_code == 409
        version = send(client, config, **request, approval=review["approval"])
        verify_pages(primary)
        for i in range(52):
            version = send(
                client,
                api + "/config",
                version=version,
                changes=[{"key": "settings:serial", "source": str(i)}],
            )
        assert send(client, api + "/elements", **history)[-1]["version"] == first
    run(target, "python3", BACKUP, "create", root / "bundle")
    run(target, "python3", BACKUP, "rehearse", root / "bundle", "--scratch", root)
    run(target, "python3", BACKUP, "restore", root / "bundle", restored)
    setup(restored)
    slots.mkdir(mode=0o700)
    with BIN.open("rb") as binary:
        digest = hashlib.file_digest(binary, "sha256").hexdigest()
    run(restored, "python3", RELEASE, slots, "stage", BIN, "tested", "--sha256", digest)
    run(
        restored,
        "python3",
        RELEASE,
        slots,
        "activate",
        "tested",
        "--sha256",
        digest,
        "--backup",
        root / "bundle",
        "--stopped",
        "--expect",
        "none",
    )
    active = slots / "current"
    assert not json.loads(run(restored, active, "schema", "check"))["steps"]
    with serve(restored, extra=STRICT, binary=active) as recovered:
        verify_pages(recovered)
        owner = login(restored, recovered)
        endpoint = recovered + "/admin/v1/elements"
        previous = send(
            owner, endpoint, action="revision", key="chunks:Footer", version=first
        )
        assert previous["source"] == footer["source"]
        version = send(
            owner,
            endpoint,
            action="save",
            version=version,
            key="chunks:Footer",
            source=previous["source"],
        )
        result = requests.get(recovered + "/about", timeout=5).text
        assert "TARGET_CONTENT" in result and "PROMOTED_FOOTER" not in result
    print("Release promotion, retention and restore OK")
