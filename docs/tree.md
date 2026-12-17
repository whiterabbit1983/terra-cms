# Tree operations and revision indexes

Historical stages 346–360. [Stages 361–375](tree-next.md) supersede the limits below for inline HTML anchors, queued tree operations, validation, segments and checkpoints.

## 346 · Offer reviewed publication-preserving copies

The administrator grid accepts preserve:true to copy stored publication flags and windows, keeping menu entries off. Default copies remain drafts. Reject detached ancestors with publication constraints, private sources and incompatible references. The full diff is bound to the revision and options.

## 347 · Select a connected subset of descendants for reviewed copies

Omit descendants to include the full branch, send [] for roots only, or list exact connected descendant IDs including intermediate parents. Reject overlaps, duplicates, unrelated IDs and broken typed references. In the grid use *, - or comma-separated IDs. Branch export remains complete.

## 348 · Resolve copied root alias collisions deterministically

With unique:true try the requested root slug first, then -2 through -10000. Reserve destination sibling slugs (including trash), newly assigned aliases, reserved segments and redirect paths. Full validation remains authoritative; review actual paths before confirming. Default collisions still fail.

## 349 · Remap simple inline Markdown links inside copied branches

Enable rewrite to remap exact root-relative inline Markdown links between copied documents in the default domain. Preserve query and fragment suffixes and leave code spans, external destinations, raw HTML and links outside the selection unchanged. Review generated content. Numeric targets and resource TVs retain their existing strict remapping.

## 350 · Browse and filter trash in the lightweight workspace

Administrators can query POST /admin/v1/trash by revision and optional q (title, alias, #ID), direct parent and offset. Results omit bodies and fields. The table shows 25 rows at a time; it does not fetch the complete site.

## 351 · Review individual and recursive restores before publication

Use the trash row to review restore (whole subtree) or restore with only:true (selected items). Ancestors must be live or included. Recheck revision, approval and normal validation. A restored document keeps its stored publication status and can become public immediately. Up to 256 status changes per plan.

## 352 · Review and purge selected trash branches

Grid purge requires deleted roots and only deleted descendants, up to 256 records, with a second revision-bound confirmation. Local resource TVs targeting removed pages block the change; ordinary site validation and lifecycle hooks still run. Purge removes active records, not historical snapshots or backups. Review dynamic links separately.

## 353 · Persist indexed tree edges and page descendants on both databases

Writer bootstrap verifies each parent against the authoritative snapshot and repairs missing or divergent edges. Structural writes batch changed edges in the resource transaction and remove purged ones. Administrator POST /admin/v1/descendants takes version, id and offset. A recursive SQL query returns at most 100 IDs in ascending order, including trashed descendants but excluding the root. The durable head is read in the same statement.

## 354 · Detach only affected segments of the page sequence

Pages are stored in copy-on-write groups of 256 references. Cloning a site copies the segment handles rather than every page handle. Point updates detach touched groups; serialization stays a flat array. Mutable scans may detach every visited group and structural insert/remove operations still reconstruct order. Tests verify sharing across segment boundaries and JSON round trips.

## 355 · Persist only changed stem posting segments

Slot 1 is a versioned manifest of 32 ordered digests. The single warm worker writes changed posting slots and the manifest atomically. Weak allocation identities detect unchanged segments even when notifications coalesce. Initial process warm-up writes all slots. Restore streams at most 16 MB of aggregate payload before accepting all hashes; invalid and legacy caches rebuild. The separate substring mask checkpoint is still monolithic. SQLite test verifies just one posting slot changes for page 2 and corrupts it before restart.

## 356 · Check delegated access and form locks on the changed page

Only the server-built local edit path uses the narrow checks. It proves unchanged order, boundaries and configuration, then checks edit grants, both page scopes, applicable form locks and required values, lease and mandatory review. Debug builds compare policy and form decisions with full evaluation. The locality fixture verifies a locked blocks TV cannot be reset while an allowed title edit succeeds.

## 357 · Index literal content and stored element references on demand

Administrator POST /admin/v1/references takes version, id and offset. A snapshot-local lazy reverse index scans nondeleted stored text, templates and chunks for simple Markdown links, quoted hrefs and numeric link tags. Returns up to 100 names per page, not source values. Source budget 64 MB and 500,000 edges. On lazy sites a cold scan may fetch many sources. Static matches can include examples and miss dynamic or domain-specific links; never use as deletion authority.

## 358 · Edit existing shared block sets centrally in the server table

With a clean editor buffer, administrators can open an existing shared set in its own visual dialog. The server validates the replacement and all affected compositions, reports the count of direct local references and binds confirmation to version, name, field and exact data. This changes every live use. Server validation still loads a full snapshot, but the browser never downloads it. HTTP and Firefox tests cover propagation and stale confirmations.

## 359 · Measure verified 201-page copy, restore and purge cycles

[Release data](tree-359.json) · `python3 tests/tree_scale.py --output /tmp/tree.json`. Fresh SQLite, three serial cycles per size, one root with 200 selected children. HTTP times in ms (median; review / confirmation where applicable). Trash ran twice per cycle, descendants fetched in two pages. Linux VmHWM is from the writer process before restart.

| Pages | Copy | Restore | Purge | Trash | Descendants | Peak KiB |
|---:|---:|---:|---:|---:|---:|---:|
| 20101 | 94.56 / 131.67 | 39.49 / 84.90 | 45.68 / 121.00 | 80.34 | 2.61 | 74728 |
| 100000 | 1118.30 / 1542.01 | 487.28 / 836.52 | 781.02 / 1185.36 | 860.46 | 6.78 | 245484 |

Checked every reviewed ID, descendant IDs, trash totals, public visibility of a sample child, final count and original versus purged paths after strict restart. This is not a concurrency or saturation test. Full validation and structural saves still scale with site size.

## 360 · Compare branch and trash behavior with recorded results

[Live processor observations and Terra replay](review-360.md) compare eleven states. Recursive restore can also revive a separately trashed child. Use the single-page option when this is not intended.
