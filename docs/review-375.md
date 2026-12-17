# Branch workload and manager review · 374–375

## Scope

[Changes and operating limits](tree-next.md). This review combines a replay of existing reference observations with new Terra-only checks. It is not a new reference installation, a reference benchmark or a claim of full parity.

## 374 · Repeated branch workload

Use the release executable from the preceding installation and a new `cargo build --release --locked` executable. The `--binary` argument selects the server for both the initial trial and strict restart. Each invocation uses fresh SQLite directories.

```sh
python3 tests/tree_scale.py --binary /path/to/previous/terra-cms --output /tmp/before.json
python3 tests/tree_scale.py --output /tmp/after.json
```

Each size uses one root plus 200 selected children, preserving publication. The fixture checks all reviewed IDs, both pages of descendants, trash counts, sample public visibility, the final table size and the original versus purged paths after restart. Each server runs three cycles in sequence. Review and confirmation are timed separately. Trash and descendant queries run twice per cycle. Peak memory is Linux writer `VmHWM` before restart. No browser, overlapping editors, search warm-up, custom models, large sources, queue waiting time or PostgreSQL timing is represented.

[Before](tree-374-before.json) · [After](tree-374.json). The baseline binary matches the SHA-256 in [stage 359](tree-359.json). Both runs were repeated sequentially on the same host after compilation. The previous binary ran first. Medians in milliseconds; paired entries show review / confirmation.

| Pages | Build | Copy | Restore | Purge | Trash | Descendants | Peak KiB |
|---:|---|---:|---:|---:|---:|---:|---:|
| 20,101 | Before | 86.64 / 139.55 | 39.18 / 85.86 | 49.38 / 127.68 | 79.18 | 2.77 | 74,160 |
| 20,101 | After | 23.90 / 67.71 | 17.47 / 64.08 | 16.72 / 96.47 | 58.08 | 2.74 | 73,932 |
| 100,000 | Before | 434.96 / 603.25 | 189.45 / 379.17 | 525.55 / 753.73 | 356.05 | 2.63 | 245,872 |
| 100,000 | After | 84.13 / 262.84 | 92.65 / 268.66 | 106.48 / 309.90 | 254.63 | 2.89 | 217,760 |

All timed mutations were faster in this run. At 100,000 pages the median descendant read was **slower** by 0.26 ms. Small samples, cache state, build environment and host load limit attribution. Compare these paired measurements, not historical absolute times. A 201-page branch remains under the immediate confirmation limit; see the functional 304-page queue test below for larger branches.

## 375 · What the checks establish

| Scenario | Evidence | Boundary |
|---|---|---|
| Copy a draft branch or keep publication; restore a separately deleted child; purge | `tests/tree_review.py` replayed all 11 [recorded reference installation states](tree-fixture.json) against the current Terra API. IDs, normalized parents, publication and deletion flags agreed. | Same [reference experiment](review-360.md), not a newly captured run. Terra defaults to draft, can select descendants and can purge just one branch. No comparison of aliases, rendered pages, ACLs or extensions. |
| Create a child through a context menu | `tests/browser.py --workspace` opened the menu in Firefox, selected a new child and checked its parent and template. `tests/tree.py` checked inherited create denial, leaf trash denial and administrator access. | Template selection was exercised in the browser's working copy. Unsaved forms and later permission or lease changes can invalidate actions. Not a complete reference context menu. |
| Review and queue a large branch | `tests/tree_jobs.py` checked a 304-record copy, restore and purge. Immediate confirmation returned 422, queued jobs completed with the expected count and revision. The copied anchor resolved inside the branch. | No split transactions, resumption, or multi-writer coordination. Large reviews still run in the request. The 1,024 limit is a cap, not a throughput guarantee. |
| Update a shared section | `tests/tree.py` checked invalid and stale submissions, a valid 100-row set that overflows a local composition, and successful public propagation. `tests/browser.py --table` exercised editing in Firefox. | Existing set only. No inference about reference Extras or an equivalent shared-block editor. |
| Restart or lose an index | `tests/checkpoint.py` checked dirty posting and mask slots after an edit and restarted with corrupted payloads. `tests/tree_jobs.py` read references before and after restart and after corruption. `tests/tree.py` checked changing a source target. | Disposable caches, not a link integrity guarantee. Computed URLs and arbitrary HTML still require review. |
| Recover from interruption or stale edits | `tests/crash.py` verified a killed temporary writer, interrupted job cleanup and a strict restart. `tests/table.py` covered task cancellation, login revocation and an upgrade from the previous release. | Not a simulated power failure during a commit. Inspect history after uncertain outcomes; never replay a running job blindly. |

Additional checks included `tests/grid.py`, `tests/locality.py`, `tests/browser.py --grid`, and the tree and table HTTP fixtures against a disposable PostgreSQL 17 instance. No production data was used. The existing [acceptance checklist](product-parity.md) covers other workspaces. In particular, this review does not certify third-party package compatibility, contextual ACL equivalence, historical erasure, cross-domain rewriting, or distributed writer failover.
