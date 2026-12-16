import json

from .project import dump


def markdown(page):
    meta = dict(page)
    body = meta.pop("content")
    return "---\n" + dump(meta) + "---\n" + body


def parse(text):
    if not text.startswith("---\n"):
        raise ValueError("Missing front matter")
    header, sep, body = text[4:].partition("\n---\n")
    meta = json.loads(header)
    if not sep or not isinstance(meta, dict) or "content" in meta:
        raise ValueError("Invalid page header")
    return meta | {"content": body}


def pages(site):
    return {
        f"pages/{p['id']}.md": markdown(p)
        for p in site["pages"]
        if not p.get("restricted") and not p.get("deleted")
    }
