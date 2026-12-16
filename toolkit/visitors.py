from pathlib import Path

from .media import encode, endpoint
from .registry import command

endpoint("visitor.list", "visitors")
endpoint("visitor.create", "visitors", "name groups:a", "sensitive")
endpoint("visitor.assign", "visitors", "name groups:a", "sensitive")
endpoint("visitor.revoke", "visitors", "name", "sensitive")
endpoint("registration.list", "registration")
endpoint("registration.configure", "registration", "enabled:b", "sensitive")
endpoint("registration.mode", "registration", "automatic:b", "sensitive")
endpoint("registration.approve", "registration", "id groups:a", "sensitive")
endpoint("registration.reject", "registration", "id", "sensitive")
endpoint("download.list", "downloads")
endpoint("download.assign", "downloads", "id groups:a", "sensitive")
endpoint("download.delete", "downloads", "id", "sensitive")


@command("download.upload", "sensitive")
def upload(client, file: str, groups: list):
    return client.post(
        "downloads",
        action="upload",
        name=Path(file).name,
        groups=groups,
        data=encode(file),
    )
