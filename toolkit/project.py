"""Format 1: JSON (a YAML subset), native UTF-8 element files, Markdown pages."""

import hashlib
import json
import os
import tempfile
from pathlib import Path

from .errors import Failure
from .registry import command


def dump(obj):
    return (
        json.dumps(obj, ensure_ascii=False, sort_keys=True, indent=2, allow_nan=False)
        + "\n"
    )


def digest(value):
    return hashlib.sha256(value.encode()).hexdigest()


def read(path):
    if path.is_symlink() or not path.is_file() or path.stat().st_size > 64_000_000:
        raise ValueError(f"Expected regular file: {path.name}")
    return path.read_bytes().decode("utf-8")


def write(path, text, replace=False):
    if path.is_symlink() or path.parent.is_symlink():
        raise ValueError("Symlinks not supported")
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        f.write(text.encode())
    try:
        if replace:
            os.replace(f.name, path)
        else:
            os.link(f.name, path)
    finally:
        Path(f.name).unlink(missing_ok=True)


def root(directory):
    p = Path(directory)
    if p.is_symlink() or (p / ".terra").is_symlink():
        raise ValueError("Unsafe workspace")
    return p.resolve()


@command("project.info", "local")
def info(client, directory: str = "."):
    """Read the local terra.yaml without opening a network connection."""
    data = json.loads(read(root(directory) / "terra.yaml"))
    if data.get("format") != 1:
        raise ValueError("Unsupported project version")
    return data


def state(directory):
    p = root(directory)
    data = json.loads(read(p / ".terra" / "state.json"))
    if data["project"] != info(None, directory):
        raise Failure(
            "WRONG_PROJECT", "Workspace descriptor does not match local state"
        )
    return p, data
