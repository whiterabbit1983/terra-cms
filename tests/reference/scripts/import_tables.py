#!/usr/bin/env python3
"""Read one reference context without modifying the source. Produces a manager snapshot."""
import argparse
import json
import os
import re
import sys
from pathlib import Path

TABLES = {
    "site_content": "id,parent,pagetitle,alias,content,template,menuindex,hidemenu,published,deleted,pub_date,unpub_date,context_key,longtitle,description,introtext,menutitle,class_key,content_type",
    "content_type": "id,mime_type",
    "site_templates": "id,templatename,content",
    "site_htmlsnippets": "id,name,snippet",
    "site_tmplvars": "id,name,type,default_text,elements",
    "site_tmplvar_contentvalues": "tmplvarid,contentid,value",
    "site_tmplvar_templates": "tmplvarid,templateid",
}


def fetch(args):
    if args.export:
        return json.loads(args.export.read_text(encoding="utf-8"))
    import pymysql
    if not re.fullmatch(r"[a-zA-Z0-9_]*", args.prefix):
        raise ValueError("Invalid table prefix")
    with pymysql.connect(host=args.host, port=args.port, user=args.user,
                         password=os.environ["SOURCE_DB_PASSWORD"], database=args.database,
                         charset="utf8mb4", cursorclass=pymysql.cursors.DictCursor) as db:
        with db.cursor() as cur:
            cur.execute("START TRANSACTION READ ONLY")
            data = {}
            for name, columns in TABLES.items():
                fields = ",".join(f"`{field}`" for field in columns.split(","))
                cur.execute(f"SELECT {fields} FROM `{args.prefix}{name}`")
                data[name] = cur.fetchall()
            db.rollback()
            return data


def identifier(value, fallback):
    return re.sub("[^a-zA-Z0-9_-]+", "-", str(value or "")).strip("-") or fallback


def resource_target(row, ids, remap, warnings):
    kind = (row.get("class_key") or "modDocument").split("\\")[-1].lower()
    value = str(row.get("content") or "").strip()
    if kind in {"modweblink", "modsymlink"}:
        match = re.fullmatch(r"(?:([0-9]+)|\[\[~([0-9]+)\]\])", value)
        if match:
            source = int(match[1] or match[2])
            if source in ids:
                return dict(type=kind[3:], target=str(remap(source)))
        if kind == "modweblink" and re.fullmatch(r"https?://[^\s]+", value):
            return dict(type="weblink", target=value)
    if kind == "modstaticresource":
        path = value.lstrip("/")
        if (re.fullmatch(r"[\w./-]+\.(?:txt|md|html?)", path, re.I)
                and all(part and not part.startswith(".") for part in path.split("/"))):
            warnings.append(f"#{row['id']}: copy {path} into storage/public before publishing")
            return dict(type="static", target="local/" + path)
    if kind != "moddocument":
        warnings.append(f"#{row['id']}: unsupported target or resource class; review unpublished draft")
        return None
    return dict(type="document")


def convert(data, context="web", home=1):
    warnings = []
    rows = sorted((r for r in data["site_content"] if r.get("context_key", "web") == context),
                  key=lambda r: (int(r.get("menuindex") or 0), int(r["id"])))
    ids = {int(r["id"]) for r in rows}
    if not 0 < len(ids) == len(rows) or home not in ids:
        raise ValueError("Expected unique resources including the home page")
    def remap(i):
        return 1 if i == home else home if i == 1 else i

    snapshot = dict(version=1, pages=[], templates={}, chunks={}, settings={}, snippets={},
                    plugins={}, variables={}, groups={}, policies={})
    names = {}
    chunk_names = {}
    tv_names = {}
    reserved = {"url", "content", "pagetitle", "title", "id", "lang"}
    def unique(raw, fallback, taken):
        name = identifier(raw, fallback)
        if name in taken:
            name = fallback
            while name in taken:
                name += "_"
        if raw != name:
            warnings.append(f"Renamed {raw!r} to {name}")
        return name

    for r in data.get("site_templates", []):
        i = int(r["id"])
        names[i] = unique(r["templatename"], f"Template{i}", names.values())
    for r in data.get("site_htmlsnippets", []):
        raw = r["name"]
        chunk_names[raw] = unique(raw, f'Chunk{r["id"]}', chunk_names.values())
    for r in data.get("site_tmplvars", []):
        i = int(r["id"])
        tv_names[i] = unique(r["name"], f"tv{i}", reserved | set(tv_names.values()))

    def markup(text):
        text = str(text or "")
        if "<?" in text:
            warnings.append("Review embedded server-side code; it will not execute")
        text = re.sub(r"\[\[~(\d+)\]\]", lambda m: f"[[~{remap(int(m[1]))}]]", text)
        for old, new in chunk_names.items():
            text = text.replace("[[$" + old + "]]", "[[$" + new + "]]")
        for r in data.get("site_tmplvars", []):
            text = text.replace("[[*" + r["name"] + "]]", "[[*" + tv_names[int(r["id"])] + "]]")
        return text

    for r in data.get("site_templates", []):
        snapshot["templates"][names[int(r["id"])]] = markup(r["content"])
    for r in data.get("site_htmlsnippets", []):
        snapshot["chunks"][chunk_names[r["name"]]] = markup(r["snippet"])
    assignments = {}
    for r in data.get("site_tmplvar_templates", []):
        assignments.setdefault(int(r["tmplvarid"]), []).append(int(r["templateid"]))
    values = {}
    inherited = {int(r["id"]) for r in data.get("site_tmplvars", [])
                 if str(r.get("default_text") or "").strip().upper() == "@INHERIT"}
    for r in data.get("site_tmplvar_contentvalues", []):
        tv = tv_names.get(int(r["tmplvarid"]))
        if tv:
            value = str(r["value"] or "")
            if value.strip().upper() == "@INHERIT":
                if int(r["tmplvarid"]) in inherited:
                    continue
                warnings.append(f"#{r['contentid']}: review per-resource inheritance for {tv}")
            values.setdefault(int(r["contentid"]), {})[tv] = value
    for r in data.get("site_tmplvars", []):
        i = int(r["id"])
        targets = assignments.get(i, [])
        if len(targets) > 1:
            warnings.append(f"{tv_names[i]}: multiple template bindings expanded to all templates")
        kind = {"textarea": "textarea", "richtext": "textarea"}.get(r.get("type"), "text")
        snapshot["variables"][tv_names[i]] = dict(
            template=names.get(targets[0], "") if len(targets) == 1 else "",
            fallback=str(r.get("default_text") or ""), kind=kind, options=[])
        if i in inherited:
            snapshot["variables"][tv_names[i]].update(binding="inherit", fallback="")
    mime_types = {int(row["id"]): row["mime_type"].lower() for row in data.get("content_type", [])}
    formats = {"text/plain":"txt", "text/xml":"xml", "application/xml":"xml", "application/json":"json"}
    used = set()
    for r in rows:
        i = int(r["id"])
        parent = int(r.get("parent") or 0)
        if i == home:
            parent = 0
        elif not parent or parent not in ids:
            parent = home
        alias = r.get("alias")
        slug = identifier(alias, f"page-{i}") if i != home else ""
        if i != home:
            while (parent, slug) in used or parent == home and slug in {"admin", "media", "files", "account"}:
                slug += f"-{i}"
            if alias != slug:
                warnings.append(f"#{i}: changed alias to {slug}")
        used.add((parent, slug))
        fields = {k: str(r[k]) for k in ("description", "longtitle", "introtext", "menutitle") if r.get(k)}
        fields.update(values.get(i, {}))
        template = int(r.get("template") or 0)
        if template not in names:
            names[template] = unique("Imported", f"Imported{template}", names.values())
            snapshot["templates"][names[template]] = "[[*content]]"
        resource = resource_target(r, ids, remap, warnings)
        mime = mime_types.get(int(r.get("content_type") or 0), "text/html")
        output = "default"
        if mime != "text/html" and resource and resource["type"] != "weblink":
            if mime in formats and i != home:
                output = formats[mime]
                warnings.append(f"#{i}: verify .{output} address and template output for {mime}")
            else:
                warnings.append(f"#{i}: unsupported content type {mime}; review unpublished draft")
                resource = None
        content = str(r.get("content") or "") if not resource or resource["type"] == "document" else ""
        if "[[" in content:
            warnings.append(f"#{i}: move tags in body content to templates or chunks")
        snapshot["pages"].append(dict(
            id=remap(i), parent=remap(parent), title=r.get("pagetitle") or f"#{i}",
            slug=slug, template=names[template], fields=fields, content=content, format=output,
            resource=resource or dict(type="document"),
            published=resource is not None and bool(int(r.get("published") or 0)), menu=not int(r.get("hidemenu") or 0),
            deleted=i != home and bool(int(r.get("deleted") or 0)),
            start=int(r.get("pub_date") or 0), end=int(r.get("unpub_date") or 0)))
    parents = {p["id"]: p["parent"] for p in snapshot["pages"]}
    for page in parents:
        node = page
        for _ in range(33):
            if node == 1:
                break
            node = parents[node]
        else:
            raise ValueError(f"Cycle or excessive nesting at {page}")
    warnings.append("Review templates, paths, TV types and custom tags. Accounts, scripts, settings and media are not imported.")
    return snapshot, warnings


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--export", type=Path)
    source.add_argument("--database")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=3306)
    parser.add_argument("--user", default="source_reader")
    parser.add_argument("--prefix", default="legacy_")
    parser.add_argument("--home", type=int, default=1)
    parser.add_argument("--context", default="web")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    result, report = convert(fetch(args), args.context, args.home)
    for line in report:
        print(line, file=sys.stderr)
    raw = json.dumps(result, ensure_ascii=False)
    if len(raw.encode()) > 16 * 1024 * 1024:
        raise ValueError("Snapshot exceeds the manager size limit")
    with args.out.open("x", encoding="utf-8") as file:
        file.write(raw)
