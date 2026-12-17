from pathlib import Path

from .pages import check
from .registry import command


def read_source(text, file):
    if (text is None) == (file is None):
        raise ValueError("Provide either --source or --file")
    return text if file is None else Path(file).read_text(encoding="utf-8")


def elements(name, key):
    @command(name + ".list", description="List " + key)
    def listing(client, offset: int = 0):
        return client.post("v1/elements", action="list", query=key + ":", offset=offset)

    @command(name + ".get", description="Read " + key)
    def read(client, name: str):
        return client.post("v1/elements", action="read", key=key + ":" + name)

    @command(name + ".update", "write", "Save guarded " + key + " source")
    def save(
        client,
        name: str,
        version: int,
        source: str | None = None,
        file: str | None = None,
    ):
        return client.post(
            "v1/elements",
            action="save",
            key=key + ":" + name,
            version=version,
            source=read_source(source, file),
        )

    @command(
        name + ".create",
        "write",
        "Create " + key + " without replacing existing entries",
    )
    def create(
        client,
        name: str,
        source: str | None = None,
        file: str | None = None,
        version: int | None = None,
    ):
        site = client.get("site")
        if version is not None:
            check(site["version"], version)
        if name in site[key]:
            raise ValueError("Already exists")
        site[key][name] = read_source(source, file)
        return client.post("site", **site)

    @command(
        name + ".delete", "sensitive", "Remove " + key + " after dependency checks"
    )
    def delete(client, name: str, version: int):
        site = client.get("site")
        check(site["version"], version)
        del site[key][name]
        return client.post("site", **site)


elements("template", "templates")
elements("chunk", "chunks")
