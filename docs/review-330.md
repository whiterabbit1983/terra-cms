# Live publication review · 330

This is a new installation, not the [older migration fixture](modx-live.md).
The [official MODX Revolution 3.2.4-pl ZIP](https://modx.s3.amazonaws.com/releases/3.2.4/modx-3.2.4-pl.zip)
had SHA-256 `2f594240d58c1c003de89eb5f50f615ee177ec624f48d8494476197048b7adc2`.
The isolated CLI installer ran with PHP 8.3.37 (PDO MySQL, mysqli, GD and ZIP)
and MariaDB 11.8.9. The database and PHP server were on an internal container network;
GETs ran inside the PHP container against its loopback server. No Extras were installed.
The temporary network, containers, custom images, installation and credentials were removed.

## Protocol

After installing the standard site, initialize the web context. Through MODX's object API
create a Visit template containing
`<article>[[*pagetitle]]|[[$Mark]]|[[*content]]|[[*Season]]</article>`,
a Mark chunk containing CLUB, and a text template variable Season with default Winter.
Link the TV to Visit. Save a published cacheable modDocument with title Sketch,
alias sketch and content First. The new ID was 2. Refresh the cache after each save.
Request `/index.php?id=2` anonymously. Update the same record with content Second
and setTVValue Season to Spring. Save, unpublish and republish, requesting each state.

For Terra, `python3 tests/live_review.py` provisions an equivalent seed in a temporary
directory, then edits through the authenticated page API and requests `/sketch`
without following redirects. This script checks the Terra side only. It does not
download MODX or automate either manager UI.

| State | MODX status and article text | Terra status and article text |
| --- | --- | --- |
| Published, default TV | 200 Sketch\|CLUB\|First\|Winter | 200 Sketch\|CLUB\|First\|Winter |
| Edit with local TV | 200 Sketch\|CLUB\|Second\|Spring | 200 Sketch\|CLUB\|Second\|Spring |
| Unpublished | 404 | 404 |
| Republished | 200 Sketch\|CLUB\|Second\|Spring | 200 Sketch\|CLUB\|Second\|Spring |

MODX emitted the stored plain word directly. Terra Markdown emits a paragraph, so
the HTML is **not** byte-identical. MODX's default 404 body began with a Home
document; error bodies were not compared. No URL rewriting was configured in MODX.
This confirms fallback, override and publication persistence for this document,
not general tag, permission, workflow or migration equivalence. There was no
comparison of throughput, upgrades, media history or Login, FormIt or VersionX.
For the separate Terra-only workload see [storage](storage.md).
