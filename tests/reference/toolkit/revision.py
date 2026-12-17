import difflib
import json

from .registry import command


@command("revision.list")
def history(client, id: int | None = None, before: int | None = None):
    if id is None:
        return client.post("action", action="history")
    return client.post("action", action="page_history", id=id, before=before)


@command("revision.get")
def revision(client, version: int, id: int | None = None):
    if id is None:
        return client.post("action", action="revision", version=version)
    return client.post("action", action="page_revision", version=version, id=id)


@command("revision.diff")
def compare(client, left: int, right: int, id: int | None = None):
    def lines(version):
        return json.dumps(
            revision(client, version, id), ensure_ascii=False, sort_keys=True, indent=2
        ).splitlines()

    return list(
        difflib.unified_diff(
            lines(left), lines(right), str(left), str(right), lineterm=""
        )
    )
