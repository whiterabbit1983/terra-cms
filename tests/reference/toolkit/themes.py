from .maps import section
from .registry import command

section("theme", "themes", str)


@command("theme.gallery")
def gallery(client, version: int):
    return client.post("components", action="gallery", version=version)


@command("theme.preview")
def preview(client, version: int, name: str, id: int):
    return client.post(
        "components", action="preview", version=version, name=name, id=id
    )


@command("theme.activate", "sensitive")
def activate(client, version: int, name: str, ids: list, approval: str | None = None):
    """Inspect proposed template changes before sending approval."""
    return client.post(
        "components",
        action="activate",
        version=version,
        name=name,
        ids=ids,
        approval=approval,
    )
