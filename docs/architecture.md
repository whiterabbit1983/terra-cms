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

## 315 · Exercise the public and independent write paths at scale

The committed lookup now also stores domain names and lazy menu positions. Sites known to have neither visitor restrictions nor publication windows skip redundant audience and expiry scans. Restricted snapshots still apply their access rules. Text-only saves preserve eligible indexes. The storage writer encodes the ID order directly rather than building a second JSON value tree.

### Short read/write experiment

Run `python3 tests/million.py --output /tmp/million.json` after a locked release build on Linux with sufficient free memory. [Raw results and executable SHA-256](million-315.json). Each size starts in a new temporary directory. Setup streams a flat JSON seed to disk before timing. Startup includes process launch, importing a fresh SQLite site and the first successful HTTP probe. The generated tree has a root, 100 sections and short documents. A simple title/body template, no menu entries, scheduled dates, TVs or access rules. The small bodies are inline: this does **not** benchmark deferred large-body reads.

| Rows | Startup s | Writer peak KiB | Median / p95 / max GET ms | Three text POSTs ms |
|---:|---:|---:|---:|---:|
| 500,000 | 10.84 | 722132 | 6.16 / 13.92 / 22.66 | 76.71, 66.42, 63.36 |
| 1,000,000 | 29.60 | 1360712 | 9.12 / 19.64 / 36.30 | 205.17, 147.24, 142.65 |

Four HTTP clients each read 20 distinct pages with query strings to bypass the response cache. The test starts three sequential administrator writes alongside the reads; not all operations necessarily overlap. It checks all bodies, increments, published markers and the final 25 table IDs before and after the writes. Commit time omits preceding detail GET and following public check. Peak comes from the specific writer's Linux VmHWM, not all processes. A memory guard stops only the temporary child if available host memory drops too low. This is a functional load check, not a sustained throughput claim.

### Comparison with the earlier table fixture

[Stage 300](table-300.json) and [stage 315](table-315.json) used [the same script](../tests/table_scale.py) in separate runs. Read cells are the median of five repeats after a first read. Write medians cover three cycles on 256 records, not the independent text endpoint. These sites include a price TV. The memory column measures cumulative child high-water marks rather than writer-only RSS. See [the earlier methodology](review-300.md).

| Rows | Measurement | Stage 300 | Stage 315 |
|---:|---|---:|---:|
| 100000 | deep (ms) | 2.85 | 2.29 |
| 100000 | label (ms) | 7.75 | 6.18 |
| 100000 | tv (ms) | 2.60 | 2.19 |
| 100000 | sorted (ms) | 7.73 | 6.19 |
| 100000 | combined (ms) | 5.07 | 4.01 |
| 100000 | replace review ms | 68.75 | 71.62 |
| 100000 | replace commit ms | 193.15 | 178.73 |
| 100000 | undo review ms | 172.88 | 190.03 |
| 100000 | undo commit ms | 316.61 | 279.83 |
| 100000 | peak child KiB | 256076 | 240628 |
| 250000 | deep (ms) | 2.65 | 2.16 |
| 250000 | label (ms) | 15.70 | 14.13 |
| 250000 | tv (ms) | 2.94 | 2.31 |
| 250000 | sorted (ms) | 12.22 | 11.48 |
| 250000 | combined (ms) | 6.99 | 6.19 |
| 250000 | replace review ms | 199.00 | 167.27 |
| 250000 | replace commit ms | 476.98 | 398.39 |
| 250000 | undo review ms | 516.89 | 430.92 |
| 250000 | undo commit ms | 859.79 | 664.44 |
| 250000 | peak child KiB | 613860 | 598068 |

At 100k both replacement and undo review regressed; the matching commit medians fell. At 250k these selected timings fell in this run. Different run times, machine load and short samples prevent attributing each difference to a particular change. No reference measurements.

### Upgrade and remaining limits

The previous stage 300 release wrote a page in disposable SQLite; the current build preserved its rendered HTML and reopened under strict schema checks. SQLite and PostgreSQL 17 were also tested with large text writes, replica refresh and restart in [body_store.py](../tests/body_store.py). A single fixture is not a universal compatibility guarantee. The writer still holds all current bodies; reconstructing many external sources can require many queries. Full workspace downloads, whole-site checks for structural operations, admin snapshot vector copying and distributed failover remain outside these optimizations.
