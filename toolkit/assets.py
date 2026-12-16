import hashlib

import requests

from .errors import Failure
from .media import listing, replace
from .project import dump, root, write
from .registry import command


@command("media.pull", "local")
def pull(client, directory: str = "media", limit: int = 20, before: int | None = None):
    """Download a page of public media to a new directory. No automatic uploads."""
    data = listing(client, limit, before)
    folder = root(directory)
    folder.mkdir(mode=0o700)
    for item in data["items"]:
        url = client.bound["url"] + "/media/" + str(int(item["id"]))
        try:
            r = client.http.get(url, timeout=30, allow_redirects=False)
        except requests.RequestException:
            raise Failure("NETWORK_ERROR", "Media download failed") from None
        if r.status_code != 200 or len(r.content) != item["size"]:
            raise ValueError("Media changed during download")
        ext = {
            "image/png": "png",
            "image/jpeg": "jpg",
            "image/webp": "webp",
            "image/gif": "gif",
        }.get(item["mime"], "bin")
        item["file"] = str(item["id"]) + "." + ext
        item["sha256"] = hashlib.sha256(r.content).hexdigest()
        with (folder / item["file"]).open("xb") as f:
            f.write(r.content)
    write(folder / "manifest.json", dump(data))
    return data


@command("media.sync", "sensitive")
def sync(client, id: int, file: str, approval: str | None = None):
    """Compare local bytes and review an existing media replacement, outside site transactions."""
    client.login()
    try:
        r = client.http.get(
            client.bound["url"] + f"/media/{id}", timeout=30, allow_redirects=False
        )
    except requests.RequestException:
        raise Failure("NETWORK_ERROR", "Media unavailable") from None
    if r.status_code != 200:
        raise ValueError("Media not found")
    if root(file).read_bytes() == r.content:
        return {"changed": False}
    return replace(client, id, file, approval)
