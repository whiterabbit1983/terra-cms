from .registry import command


@command("tree.show")
def tree(
    client,
    root: int = 0,
    depth: int = 1,
    limit: int = 50,
    offset: int = 0,
    q: str = "",
    version: int | None = None,
):
    """One bounded slice per level. Inspect next on each parent to continue."""
    if not 1 <= depth <= 32:
        raise ValueError("Depth must be 1..32")
    result = client.get(
        "v1/tree", parent=root, limit=limit, offset=offset, q=q, version=version
    )
    pending = [(p, 1) for p in result["pages"]]
    for p, d in pending:
        if p["children"] and d < depth:
            if len(pending) > 500:
                raise ValueError("Narrow the tree query")
            child = client.get(
                "v1/tree", parent=p["id"], limit=limit, version=result["version"]
            )
            p["subtree"] = child
            pending.extend((x, d + 1) for x in child["pages"])
    return result


@command("tree.actions")
def actions(client, id: int):
    return client.get(f"v1/tree-actions/{id}")


@command("tree.move", "write")
def move(client, id: int, target: int, version: int, position: str = "inside"):
    """Place before, after or inside another document."""
    return client.post(
        "v1/pages",
        action="place",
        id=id,
        target=target,
        position=position,
        version=version,
    )


@command("tree.copy")
def copy(
    client,
    id: int,
    parent: int,
    version: int,
    suffix: str = "-copy",
    rewrite: bool = True,
    unique: bool = True,
    preserve: bool = False,
):
    """Review a copy; submit the request and approval via bulk.apply."""
    request = {
        "version": version,
        "ids": [id],
        "compact": True,
        "change": {
            "action": "copy",
            "parent": parent,
            "suffix": suffix,
            "rewrite": rewrite,
            "unique": unique,
            "preserve": preserve,
        },
    }
    return {"request": request, **client.post("v1/grid", **request)}


@command("tree.export")
def export(client, version: int, roots: list):
    return client.post("v1/branches", action="export", version=version, roots=roots)


@command("tree.import", "write")
def transfer(
    client, version: int, parent: int, bundle: dict, approval: str | None = None
):
    return client.post(
        "v1/branches",
        action="import",
        version=version,
        parent=parent,
        bundle=bundle,
        approval=approval,
    )
