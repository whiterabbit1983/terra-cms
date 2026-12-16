import json

from .fields import assign
from .pages import check, get
from .registry import command


@command("block.schema")
def schema(client, id: int):
    return client.get(f"v1/blocks/{id}")


@command("block.list")
def listing(client, id: int, field: str):
    data = get(client, id)
    return {
        "version": data["version"],
        "blocks": json.loads(data["page"]["fields"].get(field) or "[]"),
    }


@command("block.import", "write")
def replace(client, id: int, field: str, version: int, blocks: list):
    """Replace the nested array using the native Terra block representation."""
    return assign(client, version, [id], field, json.dumps(blocks, ensure_ascii=False))


def edit(client, id, field, version, mutate):
    data = listing(client, id, field)
    check(data["version"], version)
    blocks = data["blocks"]
    mutate(blocks)
    return replace(client, id, field, version, blocks)


@command("block.add", "write")
def add(client, id: int, field: str, version: int, block: dict):
    return edit(client, id, field, version, lambda items: items.append(block))


def pop(items, index):
    if not 0 <= index < len(items):
        raise ValueError("Block index out of range")
    return items.pop(index)


@command("block.remove", "sensitive")
def remove(client, id: int, field: str, version: int, index: int):
    return edit(client, id, field, version, lambda items: pop(items, index))


@command("block.move", "write")
def move(client, id: int, field: str, version: int, index: int, target: int):
    def reorder(items):
        if not 0 <= target < len(items):
            raise ValueError("Target out of range")
        items.insert(target, pop(items, index))

    return edit(client, id, field, version, reorder)
