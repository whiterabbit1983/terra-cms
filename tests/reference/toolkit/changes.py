import difflib

from .project import digest, read, state
from .registry import command
from .sources import TYPES, files


def scan(directory):
    path, data = state(directory)
    old = files(data["base"])
    if data["hashes"] != {k: digest(v) for k, v in old.items()}:
        raise ValueError("Workspace base checksum mismatch")
    current = {"site.json": read(path / "site.json")}
    for kind, ext in (TYPES | {"pages": "md"}).items():
        folder = path / kind
        if folder.is_symlink():
            raise ValueError("Symlink in project")
        for file in sorted(folder.glob("*." + ext)):
            current[kind + "/" + file.name] = read(file)
    return data, old, current


def changes(old, current):
    return [
        {
            "path": name,
            "change": "added"
            if name not in old
            else "missing"
            if name not in current
            else "modified",
        }
        for name in sorted(set(old) | set(current))
        if old.get(name) != current.get(name)
    ]


@command("status", "local")
def status(client, directory: str = "."):
    data, old, current = scan(directory)
    return {"version": data["base"]["version"], "changes": changes(old, current)}


@command("diff", "local")
def diff(client, directory: str = ".", path: str | None = None):
    _, old, current = scan(directory)
    result = []
    for row in changes(old, current):
        name = row["path"]
        if path is None or path == name:
            result.extend(
                difflib.unified_diff(
                    old.get(name, "").splitlines(True),
                    current.get(name, "").splitlines(True),
                    "a/" + name,
                    "b/" + name,
                )
            )
    return "".join(result)
