"""Trusted optional cargo build, followed by a completely toolchain-free server."""

import json
import secrets
import subprocess
import tempfile
from pathlib import Path

import requests
from replica import ROOT

exe = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)

    def cli(*args, ok=True):
        result = subprocess.run(
            [exe, *args, "--json"],
            cwd=root,
            capture_output=True,
            timeout=1200,
            check=False,
            text=True,
        )
        assert (result.returncode == 0) == ok, (
            result.stderr[-1000:],
            result.stdout[-1800:],
        )
        if ok:
            return json.loads(result.stdout)["data"]

    pin = cli("release", "keygen", "--key", "key")["verify_key"]
    cli("new", "project", "--starter", "business")
    assets = root / "project/assets"
    assets.mkdir()
    content = secrets.token_bytes(128 * 1024)
    (assets / "binary.png").write_bytes(content)
    (assets / "empty.css").touch()
    opts = [
        "--directory",
        "project",
        "--site",
        "company",
        "--sequence",
        "1",
        "--key",
        "key",
        "--native",
    ]
    cli("build", *opts, "--output", "bad", ok=False)
    cli("build", *opts, "--output", "bad", "--runtime-source", "project", ok=False)
    token = secrets.token_hex(32)
    choice = 'А "quote" \\ include!()'
    for profile in ["strict", "operator"]:
        if profile == "operator":
            fields = {
                "title": {"kind": "text", "required": True},
                "num": {"kind": "integer"},
                "active": {"kind": "boolean"},
                "type": {"kind": "choice", "options": [choice]},
            }
            (root / "project/runtime.json").write_text(
                json.dumps(
                    {
                        "models": {
                            "events": {
                                "fields": fields,
                                "view": [{"field": "title", "tag": "p"}],
                            },
                            "other": {"fields": {"label": {"kind": "text"}}},
                        }
                    }
                )
            )
        info = cli(
            "build",
            *opts,
            "--profile",
            profile,
            "--runtime-source",
            ROOT,
            "--output",
            profile,
        )
        assert info["native"]
        verify = [
            "release",
            "verify",
            "--site",
            "company",
            "--verify-key",
            pin,
            "--app",
        ]
        assert cli(*verify, profile) == info
        raw = (root / profile).read_bytes()
        assert raw.count(content) == 1
        damaged = bytearray(raw)
        damaged[raw.index(content)] ^= 1
        (root / "changed").write_bytes(damaged)
        cli(*verify, "changed", ok=False)
        proc = subprocess.Popen(
            [root / profile],
            cwd=root,
            env={
                "PATH": "",
                "TERRA_PORT": "0",
                "TERRA_VERIFY_KEY": pin,
                "TERRA_SITE_ID": "company",
                "TERRA_STATE_URL": f"sqlite://{root}/state.sqlite?mode=rwc",
                "TERRA_OFFICE_TOKEN": token,
            },
            stderr=subprocess.PIPE,
            text=True,
        )
        try:
            line = proc.stderr.readline().strip()
            assert "http://" in line, line
            url = line.split()[-1]
            assert requests.get(url + "/", timeout=5).ok
            assert (
                requests.get(url + "/assets/binary.png", timeout=5).content == content
            )
            assert requests.get(url + "/assets/empty.css", timeout=5).content == b""
            assert requests.get(url + "/office", timeout=5).status_code == (
                200 if profile == "operator" else 404
            )
            assert requests.get(url + "/admin", timeout=5).status_code == 404
            if profile == "operator":
                headers = {"Authorization": "Bearer " + token}

                def save(values, model="events", url=url, headers=headers):
                    return requests.post(
                        url + "/office/records/" + model,
                        headers=headers,
                        json={
                            "version": 0,
                            "published": model == "events",
                            "fields": values,
                        },
                        timeout=5,
                    ).status_code

                good = {"title": "Test", "num": 42, "active": False, "type": choice}
                for invalid in [
                    {},
                    {"title": " "},
                    {"title": "x" * 4097},
                    {"title": "a\\0b".replace("\\0", "\0")},
                    dict(good, num=2**53),
                    dict(good, num=True),
                    dict(good, active=0),
                    dict(good, type="invalid"),
                    dict(good, unknown=True),
                ]:
                    assert save(invalid) == 422
                assert save({"title": "Test"}, "other") == 422
                assert save({"label": "hidden"}, "other") in (200, 201)
                assert save(good) in (200, 201)
                assert requests.get(url + "/api/records/events", timeout=5).json()[
                    "items"
                ] == [["Test"]]
        finally:
            proc.terminate()
            proc.wait(timeout=10)
        if profile == "operator":
            # A different validly signed model manifest cannot reuse these validators.
            end = len(raw) - 24
            start = end - 64 - int.from_bytes(raw[end : end + 8], "little")
            manifest = json.loads(raw[start : end - 64])
            manifest["features"]["models"]["events"]["fields"]["title"]["required"] = (
                False
            )
            payload = json.dumps(manifest, separators=(",", ":")).encode()
            (root / "payload").write_bytes(payload)
            # ring emits OneAsymmetricKey v2; OpenSSL expects PKCS#8 v1 without public bits.
            der = (root / "key").read_bytes()
            assert len(der) == 83 and der[:16] == bytes.fromhex(
                "3051020101300506032b657004220420"
            )
            (root / "openssl.key").write_bytes(bytes.fromhex("302e020100") + der[5:48])
            signed = subprocess.run(
                [
                    "openssl",
                    "pkeyutl",
                    "-sign",
                    "-inkey",
                    "openssl.key",
                    "-keyform",
                    "DER",
                    "-rawin",
                    "-in",
                    "payload",
                ],
                cwd=root,
                check=True,
                capture_output=True,
                timeout=10,
            )
            changed = root / "mismatched"
            changed.write_bytes(
                raw[:start]
                + payload
                + signed.stdout
                + len(payload).to_bytes(8, "little")
                + raw[-16:]
            )
            changed.chmod(0o700)
            cli(*verify, changed)
            refused = subprocess.run(
                [changed],
                cwd=root,
                env={
                    "TERRA_SITE_ID": "company",
                    "TERRA_PORT": "0",
                    "TERRA_VERIFY_KEY": pin,
                    "TERRA_STATE_URL": f"sqlite://{root}/state.sqlite?mode=rwc",
                    "TERRA_OFFICE_TOKEN": token,
                },
                text=True,
                capture_output=True,
                timeout=10,
                check=False,
            )
            assert (
                refused.returncode
                and "Compiled record contract mismatch" in refused.stderr
            ), refused.stderr
            print("Native typed validators and contract mismatch refusal OK")
        print(profile, "native ELF, raw embedded assets and signature OK", flush=True)
