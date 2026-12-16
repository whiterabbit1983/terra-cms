"""Never guess a working directory or download executable code."""

import json
import subprocess
import sys
from pathlib import Path

from .errors import Failure
from .registry import command


def tool(client, script, *args):
    if not client.confirm or client.remote:
        raise Failure(
            "CONFIRM_REQUIRED",
            "Explicit --confirm and no --remote for offline maintenance",
        )
    path = Path(__file__).resolve().parents[1] / "scripts" / script
    result = subprocess.run(
        [sys.executable, "-E", str(path), *args],
        capture_output=True,
        check=False,
        text=True,
    )
    if result.returncode:
        raise Failure(
            "MAINTENANCE_FAILED",
            "Offline operation failed; verify paths and run the operator tool for diagnosis",
        )
    try:
        return json.loads(result.stdout)
    except ValueError:
        return result.stdout.strip()


def absolute(path):
    return str(Path(path).absolute())


@command("backup.create", "local")
def create(client, destination: str, postgres: bool = False):
    """From the stopped site's directory, export a private backup. Requires --confirm."""
    return tool(
        client,
        "backup.py",
        "create",
        absolute(destination),
        *(["--postgres"] if postgres else []),
    )


@command("backup.verify", "local")
def verify(client, bundle: str):
    return tool(client, "backup.py", "verify", absolute(bundle))


@command("backup.rehearse", "local")
def rehearse(client, bundle: str, scratch: str):
    return tool(
        client,
        "backup.py",
        "rehearse",
        absolute(bundle),
        "--scratch",
        absolute(scratch),
    )


@command("backup.restore", "local")
def restore(client, bundle: str, destination: str):
    return tool(client, "backup.py", "restore", absolute(bundle), absolute(destination))


@command("upgrade.status", "local")
def status(client, directory: str):
    return tool(client, "release.py", absolute(directory), "status")


@command("upgrade.stage", "local")
def stage(client, directory: str, binary: str, label: str, sha256: str):
    return tool(
        client,
        "release.py",
        absolute(directory),
        "stage",
        absolute(binary),
        label,
        "--sha256",
        sha256,
    )


@command("upgrade.activate", "local")
def activate(
    client,
    directory: str,
    label: str,
    sha256: str,
    backup: str,
    expect: str,
    stopped: bool,
):
    if not stopped:
        raise ValueError("Stop the writer before activating a slot")
    return tool(
        client,
        "release.py",
        absolute(directory),
        "activate",
        label,
        "--sha256",
        sha256,
        "--backup",
        absolute(backup),
        "--expect",
        expect,
        "--stopped",
    )
