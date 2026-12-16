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

Use the same destination plus an optional root slug suffix (lowercase Latin, digits, hyphens and underscores). Copy up to 32 disjoint branches and 256 pages under branch-transfer rules. No domain roots, visitor-restricted content, external resource IDs or static pages. Internal resource IDs are remapped; menu, schedule, publication and translation links reset. Review embedded URLs, SEO and manager policies manually: these copies do not duplicate access policies.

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

<!-- next -->
