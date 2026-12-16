from .registry import command


@command("site.summary")
def summary(client, limit: int = 10):
    """First-level tree and revision without loading the complete site."""
    result = client.get("v1/tree", parent=1, limit=limit)
    return {
        "actor": client.user,
        "version": result["version"],
        "children": result["total"],
        "sample": result["pages"],
        "next": result["next"],
    }


@command("changes.list")
def recent(client, since: int, limit: int = 20):
    """Recent retained site commits, oldest matching first. A gap requires resync."""
    if not 1 <= limit <= 50:
        raise ValueError("Use a limit between 1 and 50")
    rows = list(reversed(client.post("action", action="history")))
    updates = [r for r in rows if r["version"] > since]
    return {
        "changes": updates[:limit],
        "more": len(updates) > limit,
        "gap": bool(rows and rows[0]["version"] > since + 1),
    }
