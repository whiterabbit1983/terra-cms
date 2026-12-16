from .errors import Failure
from .registry import command


def version(client):
    return client.get("v1/pages", limit=1)["version"]


def check(current, expected):
    if current != expected:
        raise Failure("VERSION_CONFLICT", f"Expected {expected}, found {current}")


def project(page, fields):
    if not fields:
        return page
    return {k: page[k] for k in fields.split(",") if k in page}


@command("page.list")
def listing(
    client,
    parent: int | None = None,
    limit: int = 25,
    offset: int = 0,
    version: int | None = None,
    deleted: bool = False,
    fields: str = "",
):
    """Page summaries, maximum 100. Pin version while paging."""
    data = client.get(
        "v1/pages",
        parent=parent,
        limit=limit,
        offset=offset,
        version=version,
        deleted=str(deleted).lower(),
    )
    data["pages"] = [project(p, fields) for p in data["pages"]]
    return data


@command("page.get")
def get(client, id: int, fields: str = ""):
    data = client.get(f"v1/pages/{id}")
    data["page"] = project(data["page"], fields)
    return data


@command("page.create", "write")
def create(
    client,
    title: str,
    slug: str,
    parent: int = 1,
    template: str = "Base",
    content: str = "",
    fields: dict | None = None,
    version: int | None = None,
):
    """Create an unpublished resource, never overwrite an allocated ID."""
    site = client.get("v1/pages", limit=1, allocate="true")
    if version is not None:
        check(site["version"], version)
    page = {
        "id": site["next_id"],
        "title": title,
        "slug": slug,
        "parent": parent,
        "template": template,
        "content": content,
        "fields": fields or {},
        "menu": False,
        "published": False,
    }
    result = client.post("v1/pages", action="save", version=site["version"], page=page)
    return {"id": page["id"], "version": result}


@command("page.update", "write")
def update(client, id: int, version: int, patch: dict):
    """Merge a page patch at the expected version; nested fields are replaced."""
    current = get(client, id)
    check(current["version"], version)
    if "published" in patch and not client.confirm:
        raise Failure(
            "CONFIRM_REQUIRED", "Review publication changes and use --confirm"
        )
    if not patch or set(patch) & {"id", "deleted", "restricted"}:
        raise ValueError("Invalid patch; use trash operations for deletion")
    return client.post(
        "v1/pages", action="save", version=version, page=current["page"] | patch
    )


def batch(client, version, ids, action, parent=None):
    return client.post(
        "v1/pages",
        action="batch",
        version=version,
        ids=ids,
        command=action,
        parent=parent,
    )


@command("page.delete", "sensitive")
def delete(client, id: int, version: int):
    """Move a resource and its subtree to trash."""
    return batch(client, version, [id], "trash")
