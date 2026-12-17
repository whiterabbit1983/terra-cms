from .maps import section
from .pages import check, get, update
from .registry import command

section("redirect", "redirects")
section("crawler", "crawlers")
section("error_page", "error_pages", int)


@command("seo.update", "write")
def save(
    client,
    id: int,
    version: int,
    title: str | None = None,
    description: str | None = None,
    properties: dict | None = None,
):
    """Merge SEO fields, retaining the other metadata."""
    page = get(client, id)
    check(page["version"], version)
    data = page["page"]["seo"]
    data.update(properties or {})
    if title is not None:
        data["title"] = title
    if description is not None:
        data["description"] = description
    return update(client, id, version, {"seo": data})


@command("links.check")
def links(client):
    return client.post("action", action="link_audit")


@command("seo.audit")
def audit(client):
    """Check titles and descriptions of published, visible resources for duplicates and gaps."""
    site = client.get("site")
    results = {}
    for key in ("title", "description"):
        values = {}
        for p in site["pages"]:
            if (
                not p["deleted"]
                and p["published"]
                and not p.get("restricted")
                and not p["seo"].get("noindex", False)
            ):
                label = p["seo"].get(key) or (p["title"] if key == "title" else "")
                values.setdefault(label.strip().casefold(), []).append(p["id"])
        results[key] = {
            "missing": values.pop("", []),
            "duplicates": [ids for ids in values.values() if len(ids) > 1],
        }
    return {"version": site["version"], "fields": results}
