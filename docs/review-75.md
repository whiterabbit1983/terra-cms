# Follow-up: workflows and 10,000-resource measurements

Candidate: [Terra bfda91b](https://github.com/whiterabbit1983/terra-cms/tree/bfda91b). This report separates **functional comparison with recorded results** from **performance comparison between two Terra builds**. No reference performance result is implied.

## Replay against the recorded reference observations

The [original run](migration-fixture.md) recorded the migration baseline. [tests/replay.py](../tests/replay.py) reconstructs the eight-resource table fixture and reruns the Terra converter and HTTP checks on three revisions. This time the reference is the recorded output, not a second live reference installation or a fresh database export. Two explicit migration choices are applied after conversion: local presentation for the mirror and a 301 status for the WebLink.

| Scenario | Current Terra observation | Remaining difference |
| --- | --- | --- |
| Section and article | Branch banner changes propagate, body changes follow, unpublished article returns 404. | Matching markers do not imply identical template parsing. |
| Mirror | Local title **Mirror**, empty local banner, updated source body and then 404. | Requires opting into local presentation; default remains source metadata. |
| WebLink | 301 to /section/article, then 404 without Location once the target is unpublished. | The reference installation returned an absolute numeric address even when unpublished. Terra deliberately withholds unavailable managed destinations. |
| Hidden, file and plain text | Hidden returns 404, both external file markers appear in sequence, text/plain contains exactly TEXT_MARKER. | Error markup and URLs differ. Static assets must still be copied separately. |

## Revisiting the eleven workflows

The [original review](workflow-review.md) describes each task and its evidence. This update uses the same tasks, implementation inspection and Terra tests. It does not assess arbitrary PHP packages, full manager UX or production sites.

| Workflow | Evidence and limits at the candidate revision |
| --- | --- |
| Resource tree and references | Four types, moves, internal targets and publication checks in smoke and replay. No user-defined resource classes. |
| Content types | HTML, XML, JSON and plain text with fixed suffix and response rules. Arbitrary custom MIME registration remains absent. |
| Contexts | Named domain roots, isolated settings, languages and scoped grants. Identity stores and templates are shared. |
| File elements | Administrator editing of bound files is opt-in. Filesystem changes have no automatic content version history. Lightweight element editing is separate and excludes bound files. |
| Inherited fields | Dynamic inheritance and explicit empty overrides are covered by smoke and replay. No general SQL or file bindings. |
| Field output | Typed output settings separate stored values from display. The formatter list is fixed. |
| Editor forms | Create/update profiles, per-role tabs and server-side field locks. No arbitrary manager layout scripting. |
| Dashboards | Role-specific content and schedule cards. Additional package cards remain administrator-only. |
| Permissions | Group and domain scope, inherited category rules and visitor membership. This is not a general object-level ACL matrix. |
| Media sources | Local and S3-compatible sources, named focal crops, WebP markup. No FTP or automatic regeneration of all stored derivatives. |
| Extensions | The Stamp example contributes a standalone administrator report. It cannot provision pages or install arbitrary manager scripts. |

Related workflows outside this core sample include typed sections, reusable column layouts, comment moderation, indexed search, public forms and catalog filters. These are native alternatives for selected tasks, not an audit of every third-party Extra.

## Measurements

[Raw measurements](scale-10000.json) from three alternating baseline/candidate pairs, each with a fresh temporary database. Baseline [1963ec9](https://github.com/whiterabbit1983/terra-cms/tree/1963ec9) already includes the lightweight source editor and stemming. Candidate adds resource ID and path indexes and a reusable visible link table for sites without visitor restrictions or schedules.

Linux x86-64, Rust 1.100.0 **debug** builds, Python 3.12.3, SQLite, loopback HTTP. One root, 100 sections, 9,899 short documents, one template with a chunk, breadcrumbs and a search form. No active extensions. Each entry below is the median of the three run medians, in milliseconds. Startup includes initial insertion and readiness polling. The write includes reading a chunk, changing it and committing the whole revision. No retries on failed assertions.

| Operation | Requests per run | Before | After |
| --- | ---: | ---: | ---: |
| Fresh startup | 1 | 2575.43 | 1282.59 |
| Authenticated tree branch | 10 | 15.70 | 20.06 |
| Distinct public URLs, shared page cache misses | 8 | 42.16 | 4.94 |
| Cached URL, eight concurrent clients | 100 | 11.79 | 13.83 |
| First stem query, including index construction | 1 | 364.09 | 361.23 |
| Repeated stem query matching all documents | 4 | 57.99 | 33.13 |
| Single chunk read + save | 1 | 1268.59 | 370.80 |
| First public read after save | 1 | 48.78 | 39.71 |

Distinct page misses and saves improved most. The first request of a revision still builds the link table. Tree reads and cached-request medians were **slower** in this sample. Cached-request p95 was 24.00 ms before and 23.09 ms after (median of per-run p95s). Peak process RSS medians were 88,000 and 83,792 KiB respectively. The short runs, shared host and client connection overhead make small differences inconclusive. The benchmark is not a throughput guarantee, a sustained soak, a storage limit or a claim that every operation improved.

## Reproduce

From the repository root with Python requests installed:

```sh
cargo build --locked
python3 tests/replay.py
python3 tests/scale.py --count 10000
```

Use `--binary /absolute/path/to/other/terra-cms` to test a separately built revision with the same runner. Run with Python assertions enabled. Both tools use temporary credentials, ports and directories. No working database is required. The benchmark checks response content, pagination data, search hits and immediate cache invalidation after editing.

Next tests should cover high-cardinality private branches, scheduled publications, larger documents, sustained concurrent writers, release builds and multiple host sizes. Scope filtering still scans the tree, writes validate complete snapshots and deployments still require one serving process.
