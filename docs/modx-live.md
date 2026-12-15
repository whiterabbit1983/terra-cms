# Live comparison: MODX Revolution 3.2.4-pl and Terra

## Scope and reproducibility

This is a small migration and public HTTP test, not a feature-completeness certification. It complements the [earlier documentation review](modx-review.md). Both installations were disposable. Nothing was imported into a working site.

- Reference: [official 3.2.4-pl distribution](https://modx.s3.amazonaws.com/releases/3.2.4/modx-3.2.4-pl.zip), SHA-256 observed `2f594240d58c1c003de89eb5f50f615ee177ec624f48d8494476197048b7adc2`. Clean installation, no Extras, PHP 8.3.37, MariaDB 11.8.9, default numeric URLs, web context. Confirmed HTTP 200 on the public homepage and manager login page.
- Candidate: Terra at the revision introducing this report, default SQLite setup with a fresh owner key. No active packages. Each snapshot was saved through the manager endpoint. The original source tables stayed in MODX.
- Create resources using the MODX object API. Keep home at ID 1. Add template **Review** with `[[$Label]] | [[*content]] | Banner:[[*banner]]`, chunk **Label** with `Title:[[*pagetitle]]` and text TV **banner** assigned to Review, default `@INHERIT`. Disable resource caching for the fixtures. Create the following resources in order under home except Article, which is a child of Section. Use lowercase aliases. All but Hidden are initially published.
- Export the tables listed by [the converter](../scripts/import_modx.py) to JSON. Copy the static file to the corresponding public folder. [Convert](migration.md), inspect warnings and import into a clean Terra workspace. Compare anonymous GETs without following redirects, using `/index.php?id=N` on MODX and the paths below on Terra. Inspect status, Location, Content-Type and body markers, not byte-identical HTML.
- Repeat after changing Article body from BODY_MARKER to EDITED_MARKER, the Section banner from Branch to Changed, and the static file from FILE_MARKER to NEW_FILE_MARKER. Finally unpublish Article and repeat. Export and convert again at each step. For the last state also run the converter's read-only transaction directly against MariaDB. The decoded database and table-export snapshots compared equal (8 resources).

## Observations after the converter fixes

| Resource | MODX | Terra |
| --- | --- | --- |
| 2 Section, explicit banner | 200; Branch, then Changed | /section: same markers |
| 3 Article | 200; inherited both banner values, reflected edited content; 404 after unpublish | /section/article: same sequence |
| 4 SymLink to 3 | 200; Article body, **Mirror** title and empty banner; 404 after unpublish | /mirror: Article body, **Article** title and **source** banner; 404 after unpublish |
| 5 WebLink to 3 | 301 to absolute numeric URL, even after target unpublish | /go: 302 to /section/article, then **404** when the target is unpublished |
| 6 Hidden, unpublished | 404; default site error HTML | /hidden: 404; default text error |
| 7 Static Resource, assets/sample.txt | 200; both file markers in sequence | /static: same after separate asset copy |
| 8 Plain, template 0 and text/plain | 200 text/plain; TEXT_MARKER | /plain.txt: 200 text/plain; TEXT_MARKER |

The initial conversion printed a literal @INHERIT and served Plain as HTML. The importer now maps the default binding and supported MIME records; non-HTML body substitution avoids Markdown wrappers. [HTTP regression tests](../tests/smoke.py) cover those cases. A MIME mapping does not transform arbitrary templates into valid JSON or XML.

## Migration decisions

Review mirrors whose local metadata matters. Map old numeric addresses at the edge. If a permanent redirect is required, use a retired-path rule rather than a WebLink resource. Terra intentionally withholds a managed destination when it is unavailable. Check template escaping, URL shape and error responses separately. The test did not compare production data, complete manager UX, performance, Extras, mail, media permissions or a multi-tenant deployment.
