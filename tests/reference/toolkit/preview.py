from .pages import get
from .registry import command


@command("page.preview")
def preview(
    client,
    id: int,
    title: str | None = None,
    content: str | None = None,
    output: str | None = None,
):
    """Render a proof without publishing. Optionally create a new local HTML file."""
    data = get(client, id)
    page = data["page"]
    result = client.post(
        "v1/proof",
        id=id,
        version=data["version"],
        title=title if title is not None else page["title"],
        content=content if content is not None else page["content"],
    )
    if output is not None:
        with open(output, "x", encoding="utf-8") as file:
            file.write(result["html"])
        return {"output": output, "version": data["version"]}
    return result


@command("site.preview")
def full_preview(client, id: int):
    """Render the current manager snapshot using the full preview path."""
    return client.post("preview", id=id, site=client.get("site"))


@command("site.validate")
def validate(client):
    """Run server preflight against the current saved snapshot."""
    return client.post("preflight", **client.get("site"))
