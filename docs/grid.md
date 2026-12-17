# Resource table

Open **Таблица ресурсов** in the administrator's full workspace (/admin?workspace). This is separate from the child table, lightweight editor and existing group actions. It uses the loaded site, not a server-side cursor.

## 256 · Add a configurable cross-branch resource table

The table excludes trash and restricted rows. Search ID, title or slug; toggle columns; open an editor by title. Publication shows the stored flag, not effective public visibility. Selection persists across filters and 25-row pages. Clear it explicitly before switching tasks. The existing group dialog excludes the homepage.

## 257 · Display local TV values in selectable resource columns

TV columns show stored local strings, not inherited defaults or rendered markup. A dash means no local key; an explicit empty string stays blank. Long values are abbreviated in cells. Open the document for full values.

## 258 · Combine two column filters and stable sort priorities

Two ordered rules intersect with search. Use case-sensitive equality or case-insensitive substring; blank terms disable filtering. Sort independently in either direction. Local number TVs use browser numeric precision, other columns use Russian natural ordering. ID breaks ties.

## 259 · Save three private table views per manager account

Save or reopen columns, search and rules in one of three numbered slots (8192 encoded bytes each). Loading clears selection and skips deleted columns. Uses the existing per-account preferences, last save wins. Do not enter secrets: search terms persist in the management database.

## 260 · Review and atomically switch document templates

From a clean grid expand Проверить и применить изменения. Select an existing template for 1–256 documents without models. Local TV data is retained. Administrator-only POST /admin/v1/grid takes version, ids and change. Review field pairs [old,new] (4 MB total), then repeat with approval. The digest covers revision, selection, operation and changes; the server reconstructs the plan and runs normal checks again under the write lock. No-op batches fail. One commit publishes the change immediately for live pages.

## 261 · Preview branch moves including descendant URL changes

Enter a destination parent ID. Selected descendants remain under their selected ancestors. Review old/new structural paths including unselected descendants. The grid rejects cycles and changes to inherited visitor boundaries. Manager policy inheritance, context and menus may still change; review those before moving.

## 262 · Duplicate selected resource trees as unpublished drafts

Use the same destination plus an optional root slug suffix (lowercase Latin, digits, hyphens and underscores). Copy up to 32 disjoint branches and 256 pages under branch-transfer rules. No domain roots, visitor-restricted content, external resource IDs or static pages. Internal resource IDs are remapped; menu, schedule, publication and translation links reset by default. An explicit preserve option keeps publication and schedule. Review embedded URLs, SEO and manager policies manually: these copies do not duplicate access policies.

## 263 · Review batch publication windows and clear both bounds

Both local browser date/time fields replace the current window; blanks clear bounds. Check the Unix seconds in the preview, especially near daylight-saving changes. The published flag stays unchanged. End is exclusive. This does not schedule an editorial draft.

## 264 · Patch SEO metadata and visibility flags independently

Leave individual controls unchanged or set menu, noindex, hide-from-list, hide-from-search and sitemap omission. Opt in separately to writing a common SEO title or description (empty clears it). This does not change public access or publication. Use the existing SEO panel for per-document text.

## 265 · Apply multiple TV assignments and resets in one revision

Add up to 16 different TVs. Enter stored strings or select reset to remove a local key and resume fallback/inheritance. The two-million-byte expanded patch limit includes names. Incompatible templates and invalid values abort the entire operation.

## 266 · Review bounded literal replacements in document bodies

Case-sensitive literal source replacement, including markup and links. No regular expressions or interpolation. Find 1–512 bytes, replacement 0–4096 bytes; changed bodies up to 2 MB combined, subject to the review budget. No matching changes produces an error.

## 267 · Find normalized duplicates and compare a selected document

Duplicates link later matches to the first nonblank body after NFC, lowercase and whitespace folding. Similarity compares one selected document to filtered rows using distinct words from the first 16,000 UTF-16 units of normalized source (including markup), at least three common words and Jaccard ≥ 50%. Up to 100 pairs, 12 million input units. Advisory only; no automatic deletion.

## 268 · Export filtered rows and visible columns as a CSV report

Exports all filtered rows in current order, not just checked items or the current page. Full local values including unabridged TV strings. Limit 10,000 rows, 64 columns, 8 MB UTF-8. Quoted cells including headers carry a literal apostrophe prefix. Import as text with formulas disabled. Not a round-trip editing file; protect exports containing unpublished data.

## 269 · Recover selected pages from the preceding site revision

Undo is a new reviewed commit from exactly version N−1, not necessarily your last operation. Select affected pages again. Restores entire selected page records, not ordering, settings or files. New pages go to trash; select all new descendants as well. Cannot cross visitor boundaries or a simultaneous settings change (including automatic redirects). Not for purged or deleted pages. For older states use history or restore backups.

### Example: review a cost change

1. In a clean workspace select the TV column for cost, choose a template filter and mark the pages to update. Check the selection count: filtering does not deselect hidden rows.
2. Expand **Проверить и применить изменения** and click **Добавить TV**. Choose cost and enter a compatible raw number. Click **Проверить поля**. Verify the IDs and both sides of the diff. Changing the selection or operation inputs discards the pending confirmation.
3. **Применить сразу** writes a single revision. Check the public result. To reverse it immediately, reopen the table, select the same IDs and use **Проверить возврат**. Verify the target version before confirming; even an unrelated intervening save changes which version is available.

### Request contract

Administrator session and CSRF are required for both passes. Example with two compatible pages on version 17:

```json
{"version":17,"ids":[2,3],"change":{"action":"fields","values":[["cost","250"],["badge",null]]},"compact":true}
```

POST to `/admin/v1/grid`. The first response contains `changes` and `approval`. Add the returned approval string at the top level and repeat to persist. The default confirmation response is the full manager site; `compact:true` returns the new version number. Stale versions or mismatched digests return 409. This is a consistency check, not an alternative to authentication. A direct manager API client with site write access can also use existing write routes. Standard audit and revision history apply.

| change.action | Other properties of change |
| --- | --- |
| template | name: existing template key |
| move | parent: destination ID |
| copy | parent: destination ID, suffix: string (may be empty); optional preserve, unique, rewrite, descendants (see [tree guide](tree.md)) |
| restore | deleted IDs only; only:true restores the selection without descendants |
| purge | reviewed permanent removal of deleted branches from the current site, not historical erasure |
| schedule | start, end: nonnegative integer Unix seconds; zero clears |
| visibility | Optional menu, noindex, hide_search, hide_list, omit_sitemap booleans and title, description strings |
| fields | values: list of [name, string or null] pairs |
| replace | find, replace: strings |
| undo | none; restores selected records from the preceding site commit |

The request limit is 2 MiB. The review includes affected page records and structural paths where applicable, not generated redirect changes, public HTML, asset modifications or computed permission changes. For URL changes check redirect settings before confirming. The older **Групповые действия** button opens a different direct-write dialog, not the review flow above.

## 270 · Verify reviewed grid operations on two site sizes

Use a fresh build and disposable installations:

```sh
cargo build --locked
node tests/grid.cjs
python3 tests/grid.py
python3 tests/browser.py --grid
cargo build --release --locked -j 4
python3 tests/grid_scale.py --output /tmp/grid.json
```

The HTTP fixture uses temporary SQLite by default. To check PostgreSQL supply TERRA_TEST_DATABASE_URL pointing to an empty disposable database only. It tests stale approvals, changed selections, a denied editor, account isolation, two competing confirmations (one 200, one 409) and recovery after a strict-schema restart. The browser case requires Firefox and puppeteer-core. It checks toggling a column, saving and reloading a filtered view, invalidating a review on selection change, replacing text and undoing it on the public page.

### Local timings

[Raw samples and executable SHA-256](grid-270.json). Optimized build, fresh SQLite databases on a shared Linux host, one loopback administrator client. Each installation contains a homepage, 100 sections and short synthetic documents. Three consecutive cycles per size: replace a literal in the last 256 bodies and restore all 256 from the preceding revision. No warm-up discarded. The test checks all IDs, before/after text and recovery paths in the review, version increments and public responses for both ends of each batch and one unselected neighbor after every write. It does not time the public probes.

Median elapsed milliseconds for individual HTTP requests including JSON decoding:

| Resources | Review replacement | Commit replacement | Review recovery | Commit recovery |
| ---: | ---: | ---: | ---: | ---: |
| 10,000 | 24.69 | 67.25 | 77.96 | 120.39 |
| 100,000 | 238.71 | 441.49 | 1,045.77 | 1,438.16 |

Confirmation re-plans the operation and does not include the earlier review request. Recovery reads a full previous snapshot and checks the resulting tree. Both operations still depend on total site size. These measurements use compact confirmations, not the browser's full site response or table rendering. They cover neither concurrent throughput nor long-term production load; they are not a reference comparison.
