# Storage, read paths and operations

## 301 · Separate immutable document bodies from revision headers

New writes externalize UTF-8 content from 4096 bytes (except NUL-containing strings) by SHA-256 inside the existing transaction. Smaller and older rows stay inline. Pages share text across metadata edits. Reads verify hashes; history, subset restoration and SQLite rehearsal resolve the new format. No garbage collection: immutable versions may still refer to older bodies. Stop all nodes and back up before the document-bodies ledger step. Do not mix binaries.

## 302 · Fetch externalized replica bodies after route authorization

Anonymous replicas keep only headers for large sources and fetch immutable text after resolving the visible document or mirror. Bound files and templates or chunks mentioning Search retain eager loading, as does the writer. Background indexing skips partial snapshots. No client-supplied body key is used.

## 303 · Bound the private replica source cache by bytes and entries

Each store has a separate FIFO of verified immutable sources, up to 16 MiB of text or 1024 entries. Oversized values bypass insertion. Active requests can hold references beyond eviction. No locks across database reads. This is separate from the public response cache and never grants access.

## 304 · Validate local document edits against committed tree invariants

For an unchanged ordered graph, validate menu and SEO edits locally and check one ordinary leaf slug against the committed path index. Unknown structure, models or redirect constraints on renames fall back to complete validation. No client-supplied mask. The comparison still traverses page references.

## 305 · Patch leaf routes over a shared immutable path table

An isolated leaf rename records a retired path plus replacement without copying all route keys. A delta has at most 256 keys. Descendants, order or visibility changes and exhausted deltas rebuild the index. Link tables are invalidated on rename. Unchanged positions are shared.

## 306 · Persist independent administrator text saves with server-owned deltas

Under the writer lock the table endpoint reconstructs a title/body replacement from the authorized page, checks equality of all remaining fields, leases, bindings, direct eligibility and update/save hooks. It reuses page order in SQL, writes one version plus audit/outbox in one transaction, shares routes and invalidates search. Delegated roles and other edits retain the full commit pipeline. Snapshot reference copying and optional save hooks remain proportional to site size.

## 307 · Page the media library with descending ID cursors

The workspace requests media_page with limit 50 (API 1–100), optional exclusive before and q. Global lowercased terms match metadata; narrow searches may scan. Widths are loaded only for returned IDs. Current-page filters, selections and bulk actions reset on navigation. Legacy media lists remain available.

## 308 · Load block schemas on demand for the current document

GET /admin/v1/blocks/{id} returns compatible block TV names, visible custom type names and their field keys without templates, chunks or library bodies. Requires editor and direct access plus readable editable page. The table requests it only on demand and checks revision. Writes still validate form locks and scope.

## 309 · Edit ordered content blocks without loading the complete site

Choose a compatible block field under the table editor's additional fields. Add and reorder text, quote, heading, image and available custom rows. The raw local JSON remains editable. Nested and linked rows can move as units; use the full builder to edit their interiors. Save TV uses the normal revisioned endpoint. Firefox verifies deferred loading and a persisted block.

## 310 · Index unstemmed full-text queries with conservative trigram masks

A lazy per-document 256-bit mask indexes lowercase UTF-8 byte trigrams in titles and Markdown text. A miss skips extraction; potential hits still pass current link, context and exact substring checks before scoring. A 64 MB source budget and one million rows bound construction; larger installations fall back to scanning. Stemmed search remains separate.

## 311 · Queue form mail transactionally with pinned recipients

Configured form alerts use the existing delivery outbox. Only the form key and receipt enter the message. An address digest prevents replay to a newly configured recipient. Three attempts before manual retry or discard. No guarantee of receipt or exactly-once processing. Recovery codes are never persisted as outgoing messages.

## 312 · Isolate SMTP retries and monitor delivery backlog

Independent single-consumer lanes handle SMTP and extension/webhook events. A slow relay does not hold up the latter. The manager jobs screen shows counts by state, scheduled times and retry/discard for failed entries. tests/outbox.py rejects three deliveries, restarts the server and retries the failed message successfully against a local sink.

## 313 · Probe readiness against the durable site head on both node roles

GET /account/ready returns 204 with X-Terra-Role writer or replica and no-store when the database head matches the active revision. Replicas refresh first and compare the cache epoch. Mismatch, errors or a three-second timeout yield 503. Limit probes at the proxy. This is not a write test, dependency audit or leader election.

## 314 · Rehearse abrupt writer loss and retry task recovery before claims

tests/crash.py kills only the disposable SQLite writer with SIGKILL after an acknowledged large document change. A synthetic running queue marker represents an uncertain task. Strict restart checks exact version and body, public output, integrity, payload cleanup and interrupted status without replay. Startup retries if the recovery query fails. Not a power-loss test or a kill inside a commit.

<!-- next -->
