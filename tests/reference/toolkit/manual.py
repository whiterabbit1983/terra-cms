import json
from pathlib import Path

from .registry import command, commands

BASE = Path(__file__).resolve().parents[1]


def documents():
    return {
        str(p.relative_to(BASE / "docs").with_suffix("")): p
        for p in (BASE / "docs").rglob("*.md")
        if not p.is_symlink()
    }


@command("docs.show")
def show(client, name: str, offset: int = 0, limit: int = 80):
    """Read a documentation key, e.g. guide/editing.ru. Offset counts lines."""
    if offset < 0 or not 1 <= limit <= 300:
        raise ValueError("Invalid line range")
    lines = documents()[name].read_text().splitlines()
    return {"total": len(lines), "text": "\n".join(lines[offset : offset + limit])}


@command("docs.search")
def search(client, query: str, limit: int = 10):
    if not query.strip() or not 1 <= limit <= 50:
        raise ValueError("Use a nonempty search and limit 1..50")
    matches = []
    for key, path in sorted(documents().items()):
        for line, value in enumerate(path.read_text().splitlines(), 1):
            pos = value.casefold().find(query.casefold())
            if pos >= 0:
                matches.append(
                    {
                        "document": key,
                        "line": line,
                        "excerpt": value[max(pos - 70, 0) : pos + 170],
                    }
                )
                if len(matches) == limit:
                    return matches
    return matches


@command("help")
def help_command(client, topic: str = ""):
    """Find a namespace or a single command."""
    from .cli import schema

    if topic in commands:
        return schema(client, topic)
    return sorted(n for n in commands if n.startswith(topic))


@command("examples.list")
def examples(client):
    return sorted(p.stem for p in (BASE / "examples").glob("*.json"))


@command("examples.show")
def example(client, name: str):
    if name not in examples(client):
        raise ValueError("Unknown example")
    return json.loads((BASE / "examples" / (name + ".json")).read_text())
