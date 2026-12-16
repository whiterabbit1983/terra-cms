import copy
import json
from pathlib import Path

from .changes import changes, scan
from .documents import parse
from .errors import Failure
from .project import digest, dump, write
from .registry import command
from .sources import TYPES, decode


def bind(client, data):
    if (
        client.login() != data["project"]["actor"]
        or client.bound["url"] != data["project"]["url"]
    ):
        raise Failure("WRONG_PROJECT", "Origin or identity changed since pull")


def proposal(directory):
    data, old, current = scan(directory)
    delta = changes(old, current)
    if not delta:
        raise ValueError("Nothing to apply")
    site = copy.deepcopy(data["base"])
    ids = {p["id"]: p for p in site["pages"]}
    new_id = max(ids) + 1
    for change in delta:
        name = change["path"]
        if change["change"] == "missing":
            raise ValueError(
                "Restore missing files. Deletions require separate commands."
            )
        text = current[name]
        if name == "site.json":
            config = json.loads(text)
            if set(config) != set(json.loads(old[name])):
                raise ValueError("Do not add or remove top-level site keys")
            site.update(config)
        elif name.startswith("pages/"):
            page = parse(text)
            if name in old:
                pid = parse(old[name])["id"]
                if (
                    page.get("id") != pid
                    or page.get("deleted")
                    or page.get("restricted")
                ):
                    raise ValueError(
                        "Page identity and deletion are not file operations"
                    )
                ids[pid].update(page)
            else:
                if set(page) & {"id", "deleted", "restricted"}:
                    raise ValueError("New pages must omit id, deleted and restricted")
                site["pages"].append(
                    {
                        "id": new_id,
                        "parent": 1,
                        "menu": False,
                        "fields": {},
                        "template": "Base",
                        "published": False,
                    }
                    | page
                )
                new_id += 1
        else:
            kind, key, value = decode(name, text)
            if kind not in TYPES:
                raise ValueError("Invalid source type")
            site.setdefault(kind, {})[key] = value
    return data, site, delta


@command("plan", "local")
def plan(client, directory: str = ".", output: str | None = None):
    """Validate a workspace without committing. Approval expires in 15 minutes."""
    data, site, delta = proposal(directory)
    bind(client, data)
    result = client.post("v1/plan", site=site)
    record = {
        "project": data["project"],
        "files": delta,
        "checksum": digest(dump(site)),
        **result,
    }
    if output:
        write(Path(output), dump(record))
    return record
