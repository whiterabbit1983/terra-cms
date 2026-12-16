from .registry import command
from .pull import checkout, files, snapshot
from .project import root, write
from .changes import scan, changes
from .plans import bind
from .errors import Failure


@command("rebase", "local")
def rebase(client, into: str, directory: str = "."):
    """Three-way file merge; conflicts leave both local and remote untouched."""
    data, base, local = scan(directory)
    bind(client, data)
    newest = snapshot(client)
    remote = files(newest["base"])
    edits = {}
    conflicts = []
    for row in changes(base, local):
        name = row["path"]
        if name not in local:
            conflicts.append(name)
        elif local[name] == remote.get(name):
            continue
        elif remote.get(name) != base.get(name):
            conflicts.append(name)
        else:
            edits[name] = local[name]
    if conflicts:
        raise Failure(
            "MERGE_CONFLICT", "Resolve files manually: " + ", ".join(conflicts[:20])
        )
    path = root(into)
    result = checkout(path, newest)
    for name, value in edits.items():
        dest = path / name
        dest.parent.mkdir(exist_ok=True, mode=0o700)
        write(dest, value, replace=name in remote)
    return result | {"reapplied": list(edits)}
