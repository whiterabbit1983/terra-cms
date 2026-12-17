import json
from pathlib import Path

from .errors import Failure
from .plans import bind, plan, proposal
from .project import digest, dump, read
from .registry import command


@command("apply", "sensitive")
def apply(client, file: str, directory: str = "."):
    """Commit a reviewed proposal once. Pull fresh state after a successful commit."""
    receipt = json.loads(read(Path(file)))
    data, site, delta = proposal(directory)
    bind(client, data)
    if (
        receipt["project"] != data["project"]
        or receipt["version"] != site["version"]
        or receipt["files"] != delta
        or receipt["checksum"] != digest(dump(site))
    ):
        raise Failure("PLAN_CHANGED", "Review the current files again")
    version = client.post("v1/plan", site=site, approval=receipt["approval"])
    if type(version) is not int:
        raise Failure("NOT_COMMITTED", "Expected a committed version")
    return {"version": version, "refresh": "pull into a fresh directory"}


@command("push", "local")
def push(client, directory: str = ".", dry_run: bool = False, file: str | None = None):
    """Dry run by default. A real push requires --file PLAN --confirm."""
    if dry_run or not file:
        return plan(client, directory, file)
    if not client.confirm:
        raise Failure("CONFIRM_REQUIRED", "Use --confirm to commit a plan")
    return apply(client, file, directory)
