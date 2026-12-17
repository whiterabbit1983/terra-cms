from .pages import batch
from .registry import command


@command("bulk.plan")
def plan(
    client,
    version: int,
    change: dict,
    ids: list | None = None,
    filter: dict | None = None,
):
    """Review grid changes by explicit IDs or server-side filter."""
    req = {
        "version": version,
        "ids": ids or [],
        "change": change,
        "filter": filter,
        "compact": True,
    }
    return {"request": req, **client.post("v1/grid", **req)}


@command("bulk.apply", "sensitive")
def apply(client, request: dict, approval: str, background: bool = False):
    """Submit exactly the server-reviewed request and approval; no automatic retry."""
    return client.post(
        "v1/queue" if background else "v1/grid",
        **(request | {"approval": approval, "compact": True}),
    )


@command("bulk.batch", "sensitive")
def apply_batch(
    client, version: int, ids: list, action: str, parent: int | None = None
):
    """Immediate publish, unpublish, restore, move or trash."""
    return batch(client, version, ids, action, parent)


@command("bulk.tasks")
def tasks(client):
    return client.post("v1/tasks")


@command("bulk.cancel", "sensitive")
def cancel(client, id: str):
    return client.post("v1/tasks", cancel=id)
