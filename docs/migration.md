# Bringing content from MODX

Use a backup or read-only account. The converter reads **one context** and creates a new file without changing the source. It is not a database restore tool. Inspect all imported markup and code before previewing it or granting access.

## Convert an export

Provide a JSON object whose keys are unprefixed table names and values are arrays of row objects. Required: site_content. Optional: content_type, site_templates, site_htmlsnippets, site_tmplvars, site_tmplvar_contentvalues and site_tmplvar_templates. See [the column list](../scripts/import_modx.py) and [fixture](../tests/smoke.py). A raw SQL dump is not accepted.

```sh
python3 scripts/import_modx.py --export tables.json --home 1 --context web --out converted.json
```

## Read a database

Install PyMySQL in an isolated Python environment. Supply MODX_PASSWORD through a private environment variable. Use a local database copy or a protected tunnel. Specify the actual home resource ID, table prefix and context:

```sh
python3 scripts/import_modx.py --database example --user modx_reader \
  --prefix modx_ --context web --home 1 --out converted.json
```

## Review and apply

Read the warnings. Check the home page, aliases, internal links, publication dates, templates, chunks and TV values. The home ID maps to 1 and previous ID 1 swaps with it. Other top-level documents are attached to the home page. Unsupported aliases are normalized. Web links accept HTTP(S), numeric IDs and simple `[[~id]]` references. Mirrors use managed IDs. File-backed resources map supported relative paths to `local/`; copy the corresponding text files to `storage/public`. Unsupported classes and unrecognized targets become **unpublished drafts** with a warning. Fix broken references or cycles before saving. Complex TV types become text; multi-template bindings broaden to all templates.

The exact TV default `@INHERIT` maps to dynamic inheritance, not a copied string. Review explicit per-resource bindings and other expressions. Include the content_type table and site_content.content_type for MIME mapping: text/plain becomes .txt, text/xml and application/xml become .xml, and application/json becomes .json. The home page must be HTML. Unsupported MIME types on documents require draft review. Omitting the MIME table retains the legacy HTML default. See [the live comparison](modx-live.md) for redirects and mirror differences.

Open **Импорт**, export a backup of the current site, select the converted file and confirm replacement of the editor state. Preview multiple pages before using **Сохранить всё**. An import replaces the snapshot rather than merging it. Test on a separate site first.

Users, permissions, system settings, media, scripts, custom tables and installed packages are not transferred. Copy assets separately and review links. Rebuild custom behavior as [extensions](extensions.md). Move tags in page bodies to templates or chunks. Automatic conversion does not guarantee equivalent rendering.
