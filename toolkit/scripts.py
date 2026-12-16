from .elements import elements
from .registry import command

elements("snippet", "snippets")
elements("plugin", "plugins")


@command("element.history")
def history(client, key: str, before: int | None = None):
    return client.post("v1/elements", action="history", key=key, before=before)


@command("element.revision")
def revision(client, key: str, version: int):
    return client.post("v1/elements", action="revision", key=key, version=version)


@command("element.suggest")
def suggest(client, prefix: str):
    return client.post("v1/elements", action="suggest", prefix=prefix)
