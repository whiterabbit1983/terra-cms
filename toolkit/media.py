import base64
from pathlib import Path

from .registry import Operation, command, commands


def endpoint(name, route, args="", effect="read", action=None):
    """Bind a fixed operation, never an arbitrary URL. ?field is optional."""
    fields = {}
    required = []
    for spec in args.split():
        key, _, kind = spec.lstrip("?").partition(":")
        fields[key] = {
            "type": {
                "": "string",
                "i": "integer",
                "b": "boolean",
                "a": "array",
                "o": "object",
            }[kind]
        }
        if not spec.startswith("?"):
            required.append(key)

    def call(client, **kwargs):
        if action is not False:
            kwargs["action"] = action or name.split(".")[-1]
        return client.post(route, **kwargs)

    if name in commands:
        raise ValueError(name)
    commands[name] = Operation(
        name, call, effect, f"Manager {route}: {name}", fields, required
    )


def encode(path):
    with Path(path).open("rb") as stream:
        data = stream.read(16_000_001)
    if not data or len(data) > 16_000_000:
        raise ValueError("Invalid upload length")
    return base64.b64encode(data).decode()


@command("media.upload", "write")
def upload(client, file: str):
    """Upload a single local image; returns its media ID."""
    return client.post(
        "action", action="upload", name=Path(file).name, data=encode(file)
    )


@command("media.list")
def listing(client, limit: int = 25, before: int | None = None, q: str = ""):
    return client.post("action", action="media_page", limit=limit, before=before, q=q)


@command("media.replace", "sensitive")
def replace(client, id: int, file: str, approval: str | None = None):
    return client.post(
        "media", action="replace", id=id, data=encode(file), approval=approval
    )


endpoint("media.crop", "action", "id:i x:i y:i", "write")
endpoint("media.delete", "action", "id:i", "sensitive")
endpoint("media.describe", "action", "ids:a alt", "write")
endpoint("media.history", "media", "id:i")
endpoint("media.restore", "media", "id:i revision:i ?approval", "sensitive")
endpoint("media.folders", "media")
endpoint("media.duplicates", "media")
endpoint("media.create", "media", "path", "write")
endpoint("media.remove", "media", "path", "sensitive")
endpoint("media.move", "media", "ids:a folder", "write")
endpoint("media.tags", "media", "ids:a tags:a", "write")
endpoint("media.metadata", "media", "ids:a ?caption ?credit ?alt", "write")
