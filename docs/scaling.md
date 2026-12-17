# Incremental operations

## 331 · Resolve only the authorized document for local writer edits

A lazy writer reads the selected source after access and revision checks. The local transaction preserves all other immutable references. Structural saves and subscribed whole-site save hooks still load a full snapshot. tests/locality.py temporarily breaks an unrelated body, observes a failed full read and successful independent edit, then repairs the fixture and checks both documents after restart.

## 332 · Load one live source for editorial drafts

Calendar queries read headers. Draft work resolves only the eligible page before fingerprinting and checking the proposed edit. Publication still loads the authoritative full site. The isolation fixture checks draft creation and live text separation.

## 333 · Validate nested block and collection edits in isolation

Local replacements use the same recursive block resolver and gallery/repeater constraints as full saves. Linked sets are expanded for validation, not copied into the page. Models, custom validators and unsupported fields retain the full path.

## 334 · Preserve delegated policy checks on independent document saves

Eligible editor and custom-role patches use single-record persistence after normal scope, form, lease and mandatory-review comparisons. Authorization still examines page metadata. An editor credential updates one title while a different external source is unavailable.

## 335 · Persist revision-bound substring exclusion masks

Warm search stores the ordered trigram masks separately from stem postings. Both slots verify format, revision, digest and a 16 MB payload limit. Masks require exact row count; above 160,000 rows they remain in memory only. Unavailable masks fall back to rebuild or exact scanning. Visibility and final substring checks remain authoritative.

## 336 · Share unchanged stem posting shards across edits

Partition by document ID into 32 immutable shards. A local change detaches one shard, not every posting or excerpt. Query results merge disjoint IDs. Multi-document updates clone only touched shards; checkpoint v2 rejects old layouts. Total token counts still scan the count maps; background persistence still serializes the whole derived index. Unit tests compare rebuilds and verify sharing.

## 337 · Cover larger subtrees with bounded route overlays

A validated move can patch up to 4,096 affected pages within an 8,192-key overlay. Child lists cap unrelated wide groups; any overflowing affected group forces a full rebuild. Structural planning still scans metadata. Tests check one thousand descendants, old paths and route-base identity.

## 338 · Index incoming structural and typed resource references

Administrator POST /admin/v1/incoming accepts id, version and optional offset. A lazy ordered per-snapshot index returns 100 source ID/type pairs at a time; the table shows the first page and total. Includes direct parents, numeric mirror and redirect targets and local resource TVs on nondeleted pages. Two million edge budget. This is not a crawl or proof that a page is unused.

## 339 · Edit responsive section styles in the lightweight workspace

Nested containers and sections have enumerated padding, width, alignment, device visibility and optional color controls. The normal server style validator applies to proof and persistence. Firefox checks the rendered padding in an isolated proof.

## 340 · Link and detach compatible shared block sets on demand

The composition response includes compatible set names only. Link at the root or detach by fetching the selected validated set with the same page, version and TV checks. Stale or disconnected controls cannot apply the result. Editing the shared definition itself stays in the full workspace.

## 341 · Deduplicate immutable image archives by verified SHA-256

New media_history rows hold empty inline bytes and point to media_blobs by checksum. Reuse verifies byte equality; restore verifies the digest. Old nonempty inline rows retain precedence. SQLite backup and archive checks follow both formats. Three outgoing revisions in the fixture share two binaries. Upgrade every node and backup tool together. `TERRA_TEST_MEDIA_PREVIOUS=target/pre331 python3 tests/media.py` rehearsed a stage-330 SQLite upgrade using the earlier release to replace an original, then the new build to restore that inline revision, verify deduplication and exercise retention. This does not establish general downgrade compatibility.

## 342 · Apply optional per-image retention on replacement

Default retention is unlimited. Set TERRA_MEDIA_KEEP=1..10000 before startup to keep the newest N originals per image. The next confirmed replacement or restore prunes older revisions for that image and removes only blobs without other history references, in the same audited transaction. Lowering the value is destructive; take a backup first. Deleted assets are not processed.

## 343 · Verify and collect unreachable archives on offline PostgreSQL

Stop all nodes and back up first. From the installation directory run `target/release/terra-cms archive` with TERRA_DATABASE_URL set privately. This checks the schema, obtains NOWAIT table locks, verifies bodies, archived images and checksummed originals, then proposes up to 100 orphan document/image blobs. Repeat `archive TOKEN` for the same verified selection. All resource versions and image history count as references. No old revisions are removed. A failed check aborts the transaction. Run `bash tests/archive_pg.sh` with Docker after a debug build to exercise isolated PostgreSQL 17 databases.

## 344 · Exercise concurrent edits, search and protected routes under load

[Release results](contention-344.json) from `python3 tests/contention.py --output /tmp/report.json`: 120 s, fresh SQLite, 12,000 pages (1,200 padded bodies), warm search. Four paced readers checked 2,598 uncached documents, 2,598 stem searches excluding private and future results, 2,659 private responses (401) and 2,664 future responses (404). Two independent administrator sessions raced on the same revision every five seconds: 24 successful updates (median 14.26 ms), 24 expected conflicts. Verified every winner and the final text and lookup after strict restart. Peak writer VmHWM 96,584 KiB. No saturation or reference performance comparison; different size and authorization workload than stage 329.

## 345 · Verify manager operations against a fresh installation

[Processor and API comparison](review-345.md) records the observed publication flags, including the deliberate draft-only behavior of Terra copies.
