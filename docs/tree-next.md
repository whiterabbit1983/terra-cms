# Branch operations, checkpoints and manager controls · 361–375

These updates follow [the previous tree review](tree.md). There is no new SQL schema step. Before upgrading, check for existing settings named `tree_max_depth`, `tree_max_children` or beginning with `tree_child_`. These names now have validation rules. Stop mixed-version writers, back up and let the new writer rebuild old optional checkpoints. Generate fresh approvals after upgrading.

## 361–363 · Validate changes against the committed tree

- **Append:** verify the complete original prefix, revision and elements, then check new IDs, page fields, references, paths, depth and collisions with the committed route index and other additions. This applies to eligible imports as well as duplicate plans. No client-supplied list of trusted changes. Domain roots, audience restrictions on additions, non-default formats, models, crawler rules, configured structural limits and missing indexes take the full path.
- **Trash and restore:** an isolated change to the deletion flag on a non-home page can reuse the validated record when there are no models. A model may require a field inherited through a visible parent. For purge, prove that all survivors are unchanged and in order, only trashed records disappeared, and no surviving parent or typed route target was removed. Sites with additional ID constraints use full validation. Grid resource-TV checks, permissions, locks, approvals, hooks and atomic writes still apply. Purge is not historical erasure.
- **Order:** split an overflowing 256-entry segment on insert. Detach only changed segments on remove or retain; update end offsets instead of copying every subsequent record. Serialization remains a flat array. Sparse segments can persist until reload. Retain, comparing a prefix, preparing routes and revision persistence can still traverse the site.

## 364–368 · Reuse derived data

`POST /admin/v1/references` is still an administrator-only, advisory lookup. The first request for a revision checks slot 3 in `search_checkpoint` before scanning bodies. A missing, stale or corrupt checkpoint rebuilds. The next request can persist the current index, including after an incremental update. Checkpoints over 16 MB are skipped. The original source and edge budgets still apply. Nothing in this cache authorizes deletion.

A warm index can replace edges from up to 256 changed page sources without re-parsing other bodies. This still compares headers and copies/sorts edges. Changes to path identity, page order, templates, chunks or file bindings and unavailable changed bodies invalidate the index. The next cold request can be costly.

The `rewrite` option also remaps literal root-relative `href` values on inline Markdown HTML anchors with quoted attributes. Query strings, fragments and other attributes remain unchanged. Review the diff. This is not a general HTML parser: raw HTML blocks, dynamic URLs, unquoted attributes, absolute URLs and domain changes are outside the contract. Code spans are not rewritten.

The substring checkpoint now uses a revision-bound manifest in slot 2 and ordered SHA-256-checked groups of up to 1,024 masks in slots 201–357. The warm worker writes changed groups and the manifest in one transaction. It still serializes and hashes all groups; the first save per process writes all groups. The existing 160,000-mask and 16 MB persistence limits remain. A bad group invalidates the entire derived result. Stem postings remain separate.

For a single replacement of an existing shared set, check the library and re-expand only compatible documents directly using the changed set. The scan still reads the field values; a large composition can fail even if the set is valid alone. Models, field changes and mixed edits fall back to full validation. The manager still materializes the authoritative snapshot.

## 369–370 · Review synchronously, commit large branches via the queue

1. Review `copy`, `restore` or `purge` via `POST /admin/v1/grid`. Check every change. The API reports `background:true` for 257–1,024 changed records. Immediate confirmation then returns 422. Root and explicit selection caps remain: 32 copy roots, 256 grid IDs, 8 MB branch bundle and 4 MB review budget. Standalone import/export remains limited to 256 records. Extension validators can impose smaller limits.
2. Submit the same request plus `approval` to `/admin/v1/queue`. The full manager grid offers background confirmation; large trash actions in the table use the queue after confirmation. The response is a job ID, not a completed revision. Stay logged in.
3. Open **Мои фоновые операции** in the table. `/admin/v1/tasks` reports phase 0 waiting, 1 planning, 2 confirming/writing, 3 done. Check `state` for conflicts, cancellation, interruption, expiry or failure. `count` is the plan size, not a partial success count. A successful job retains the count instead of its input; its new version is the reviewed version plus one. Refresh before editing. Interrupted commits are not replayed. See [queue guarantees](table.md).

These are still single-writer transactions, not resumable batches. Planning, approval validation and final conflict checks are not skipped.

## 371–373 · Configure the document tree

Set optional global keys in the manager's settings tab. These are plain strings, not context overrides.

| Key | Meaning |
|---|---|
| `tree_max_depth` | 1–32 parent edges from home (depth zero), counting domain roots as children. Without this setting the original URL depth check remains. |
| `tree_max_children` | 1–1,000,000 direct children per parent, including trash. Purge or move children to free capacity. |
| `tree_child_document`, `tree_child_static`, `tree_child_symlink`, `tree_child_weblink` | Existing template name to preselect for a new child in the full editor. |
| `tree_child_model_NAME` | Override the type default for a parent with existing model `NAME`. |

Limits apply to the existing tree immediately; incompatible site changes are rejected. Child-template selection is a creation default, not an access rule. Without a mapping, the child inherits the parent's template. Form defaults then apply. Existing pages and copies are not retemplated.

Right-click a saved page in the full workspace. `GET /admin/v1/tree-actions/{id}` checks readability, role grants, inherited denials, direct access and tree capacity. Trash is offered only for eligible non-home leaves without another editor's lease or mandatory publication review. This is a snapshot hint, not authorization: unsaved edits, form constraints or a later lock can still prevent saving. Saving still runs the normal server checks.

## 374–375 · Evidence

[Measurements, regression coverage and remaining differences from recorded behavior](review-375.md).
