import json

from .maps import section
from .registry import command

section("section", "block_library")


@command("section.replace", "write")
def replace(
    client,
    version: int,
    name: str,
    field: str,
    blocks: list,
    approval: str | None = None,
):
    """Review first; repeat with the approval to replace a shared set."""
    return client.post(
        "v1/shared",
        version=version,
        name=name,
        field=field,
        data=json.dumps(blocks, ensure_ascii=False),
        approval=approval,
    )


@command("section.composition")
def composition(client, id: int, version: int, field: str, library: str | None = None):
    return client.post(
        "v1/composition", id=id, field=field, library=library, version=version
    )
