"""Build a signed repository from reviewed Terra packages, using an offline Ed25519 key."""
import argparse
import base64
import json
from pathlib import Path
import subprocess
import tempfile
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("key", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("packages", nargs="+", type=Path)
    args = parser.parse_args()
    public = subprocess.check_output(["openssl","pkey","-in",args.key,"-pubout","-outform","DER"])
    if len(public) != 44 or public[:12] != bytes.fromhex("302a300506032b6570032100"):
        parser.error("Expected an Ed25519 key")
    if len(args.packages)>64 or any(p.stat().st_size>1_500_000 for p in args.packages):
        parser.error("Too many packages or file too large")
    packages = [p.read_bytes().decode("utf-8") for p in args.packages]
    for package in packages:
        json.loads(package)
    now = int(time.time())
    payload = json.dumps(dict(format="terra-catalog-v1",issued=now,expires=now+86400,packages=packages))
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/"payload"
        path.write_text(payload)
        sig = subprocess.check_output(["openssl","pkeyutl","-sign","-rawin","-inkey",args.key,"-in",path])
    result = json.dumps(dict(payload=payload,signature=base64.b64encode(sig).decode()))
    if len(result)>8_000_000:
        parser.error("Envelope exceeds 8 MB")
    with args.output.open("x") as stream:
        stream.write(result)
    print(base64.b64encode(public[-32:]).decode())


if __name__ == "__main__":
    main()
