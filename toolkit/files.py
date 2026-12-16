from .media import endpoint, encode
from .registry import command


@command("files.upload", "write")
def upload(client, source: str, path: str, file: str):
    return client.post(
        "files", action="upload", source=source, path=path, data=encode(file)
    )


@command("files.list")
def listing(client, source: str, path: str = ""):
    return client.post("files", action="list", source=source, path=path)


endpoint("files.mkdir", "files", "source path", "write")
endpoint("files.move", "files", "source path dest", "write")
endpoint("files.delete", "files", "source path", "sensitive")
endpoint("source.read", "element", "reference")
endpoint("source.history", "element", "reference ?before:i")
endpoint("source.revision", "element", "reference id:i")
endpoint("source.write", "element", "reference version:i hash source", "sensitive")
