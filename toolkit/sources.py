"""Percent-encoded filenames represent exact element keys, never filesystem paths."""

import json
from urllib.parse import quote, unquote

from .documents import pages
from .project import dump

TYPES = {
    "templates": "html",
    "chunks": "html",
    "snippets": "rhai",
    "plugins": "rhai",
    "variables": "json",
    "models": "json",
    "block_library": "json",
    "webforms": "json",
    "contexts": "json",
    "themes": "json",
    "settings": "json",
}


def filename(kind, key):
    encoded = quote(key, safe="")
    if not encoded or len(encoded) > 240 or encoded.startswith("."):
        raise ValueError("Unsupported key for file export")
    return f"{kind}/{encoded}.{TYPES[kind]}"


def decode(name, text):
    kind, leaf = name.split("/")
    key = unquote(leaf.rsplit(".", 1)[0])
    if filename(kind, key) != name:
        raise ValueError("Noncanonical source filename")
    return kind, key, json.loads(text) if TYPES[kind] == "json" else text


def files(site):
    result = pages(site)
    config = {}
    for kind, values in site.items():
        if kind in ("version", "pages", "element_access"):
            continue
        if kind not in TYPES:
            config[kind] = values
            continue
        for key, value in values.items():
            dest = filename(kind, key)
            result[dest] = dump(value) if TYPES[kind] == "json" else value
    result["site.json"] = dump(config)
    return result
