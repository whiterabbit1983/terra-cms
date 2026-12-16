from .project import root, write, dump, digest
from .registry import command


def files(site):
    from .documents import pages

    return pages(site) | {
        "site.json": dump(
            {k: v for k, v in site.items() if k not in ("version", "pages")}
        )
    }


def snapshot(client):
    site = client.get("site")
    return {
        "project": {"format": 1, "url": client.bound["url"], "actor": client.user},
        "base": site,
    }


def checkout(path, data):
    if path.exists() and any(path.iterdir()):
        raise ValueError("Use an empty workspace; local changes are never overwritten")
    path.mkdir(mode=0o700, parents=True, exist_ok=True)
    (path / ".terra").mkdir(mode=0o700)
    write(path / ".gitignore", ".terra/\n*.plan\n")
    write(path / "terra.yaml", dump(data["project"]))
    content = files(data["base"])
    for name, value in content.items():
        dest = path / name
        dest.parent.mkdir(mode=0o700, exist_ok=True)
        write(dest, value)
    data["hashes"] = {name: digest(value) for name, value in content.items()}
    write(path / ".terra" / "state.json", dump(data))
    return {
        "directory": str(path),
        "version": data["base"]["version"],
        "files": len(content),
    }


@command("pull", "local")
def pull(client, directory: str = "."):
    """Export a working tree, not passwords, private submissions or a database backup."""
    return checkout(root(directory), snapshot(client))
