from .registry import command


@command("trash.list")
def listing(
    client, version: int, q: str = "", parent: int | None = None, offset: int = 0
):
    return client.post("v1/trash", version=version, q=q, parent=parent, offset=offset)


def review(client, id, version, change):
    req = {"ids": [id], "version": version, "change": change, "compact": True}
    return {"request": req, **client.post("v1/grid", **req)}


@command("trash.restore")
def restore(client, id: int, version: int, only: bool = False):
    """Review restoration. Use bulk.apply for the commit."""
    return review(client, id, version, {"action": "restore", "only": only})


@command("trash.purge")
def purge(client, id: int, version: int):
    """Review permanent removal, not erasure of history."""
    return review(client, id, version, {"action": "purge"})
