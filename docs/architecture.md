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

<!-- next -->
