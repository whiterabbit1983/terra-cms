# Storage, editing and continuity

## 316 · Batch verified source reads by digest

Reconstruction of a full or selected revision groups references by digest, streams up to 64 distinct keys per query inside the original transaction and shares one immutable string per digest. Missing or corrupt sources abort the read. Legacy inline rows remain supported.

## 317 · Load externalized writer bodies on demand after restart

Set TERRA_LAZY_WRITER=1 for eligible sites. A restarted writer can serve public documents and authorized single-page reads from immutable body keys without keeping all large sources. Full workspace, body searches and mutations materialize a private complete snapshot before access. Commit preparation rejects unresolved bodies. Bound files and Search templates or chunks stay eager; default off.

## 318 · Release verified writer sources after publication

Eligible lazy writers reuse the per-store 16 MiB / 1024-entry FIFO for public and individual editor reads. After a successful commit drop large encoded values in the published snapshot, retaining approved digest references. Unchanged legacy inline rows are not assumed external. This limits the idle source cache, not peak memory during validation, imports, full snapshots or concurrent reads.

## 319 · Checkpoint warm stem indexes by revision and format

With TERRA_SEARCH_WARM=1, the writer persists one bounded (16 MB serialized) derived index. Matching nodes verify the revision, format-specific checksum and JSON before reuse. Partial snapshots skip recovery. Cold, invalid or over-budget data falls back to existing search behavior. The cache includes excerpts: protect backups like content.

## 320 · Update warm postings for independent page edits

A server-constructed edit updates the changed document’s stem counts, postings and excerpt without reparsing other documents. The immutable index is cloned and postings are scanned to remove prior entries. Non-search changes share the index. Checkpoints refresh for newer or repaired same-version data. Corrupt checkpoints are ignored.

## 321 · Save validated scalar TV edits through the single-record path

For administrators on documents without site models, a single local text, textarea, numeric, date, time, checkbox or color change can use independent persistence. Type, template, key and size constraints still apply. Custom fields, translations, complex data and delegated users retain full checks.

## 322 · Validate and persist independent SEO changes with dedicated audit events

A server-constructed administrator SEO patch with no other differences can use single-record persistence. Validate the entire SEO structure, update the search view when necessary, deliver the normal update hook, and record resource.seo rather than a text edit. Invalid patches fall through full validation.

## 323 · Patch bounded descendant routes after a branch move

After normal access and tree checks, an order-preserving single-root move or rename can reuse the immutable route base. Collect descendants, retire old keys before installing new ones, invalidate link tables. A temporary children map can still scan the site. More than 256 accumulated keys, reordering, multiple roots and visibility changes use full reconstruction.

## 324 · Fetch validated per-document block compositions on demand

POST /admin/v1/composition with version, id and field checks direct access, read/edit permissions and block TV compatibility, then validates the nested tree and linked data. It returns local rows and an expanded row count, not the entire shared library. The table discards stale asynchronous selections.

## 325 · Edit nested sections and preview unsaved blocks in the server table

Compose, reorder, duplicate and delete nested sections, containers and two-column layouts. Editors keep linked sets as references. Administrators can proof one changed blocks field against the document template in a sandbox without persisting it. Advanced styles and shared-library authoring stay in the full workspace. Firefox checks nested proof, independent save and absence of /admin/site.

## 326 · Archive previous media originals atomically with replacements

Each confirmed replacement archives the exact outgoing bytes, MIME, digest, actor and timestamp under a per-image sequence in media_history. The approval includes the sequence to distinguish repeated content. Administrator history lists the newest 50 metadata entries; binary history is not served publicly. Deleting the public image does not erase the archive. Plan for database and backup growth.

## 327 · Restore reviewed originals through the image replacement pipeline

Administrators can select a previous revision from Versions in the image library. The server verifies bytes and binds review to the archive revision, live sequence, before/after hashes, focal point and presets. Confirmation preserves the public identity and current metadata, rebuilds derivatives, archives the outgoing original and audits media.restore. Missing or incompatible images cannot be restored.

## 328 · Verify SQLite archives and review unreachable source cleanup

Stop every node and back up first. Run `python3 scripts/archive_check.py /absolute/path/to/terra.sqlite`. This offline exclusive transaction scans all document versions (including those outside retained site snapshots), verifies source digests, all archived images and checksummed originals, and proposes at most 100 unreferenced document bodies. Repeat with `--delete-reviewed TOKEN` to recheck and remove that exact set. No media history, missing references or public assets are collected. SQLite backup checks also verify archived originals. For PostgreSQL see the [later archive command](scaling.md).

## 329 · Measure sustained reads and edits with large externalized documents

[Raw release results](mixed-329.json), `python3 tests/mixed.py --output /tmp/mixed.json`: fresh SQLite with 20,000 documents (2,000 include 6 KiB of padding), eager writer, 120 seconds, four paced readers alternating ordinary and cache-bypassing URLs. 23,237 checked GETs: median 4.80 ms, p95 9.26, p99 12.71, max 28.92. All 24 single-document commits succeeded in 13.18–38.92 ms excluding detail fetch and follow-up checks. Peak writer VmHWM 80,208 KiB. Checked final marker on a strict lazy restart. This is a fixed hot set, simple templates, one editor, no search, policy or media traffic; not saturation or a million large documents.

## 330 · Live publication comparison

See [MODX Revolution 3.2.4-pl and Terra](review-330.md) for observed states, protocol and rendering differences.
