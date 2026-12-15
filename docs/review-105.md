# Terra workflow audit after stage 104

**Scope.** This is a task comparison against the official MODX documentation
at `68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e` and the [recorded live fixture](modx-live.md).
The tests below run on Terra, not a new MODX installation. No percentage, speed
comparison with MODX or blanket compatibility claim follows from these checks.

## Check the migrated site two ways

Run `cargo build --locked` and `python3 tests/replay.py`. The first path imports
each of three revisions reconstructed from table data. The second imports only
the initial site, then edits the parent TV and article body independently,
updates the external file and unpublishes the article. The second path must also
reject a stale save from the previous revision. The test compares seven routes
at each state for status, Location, content type and successful response bodies.
Error bodies are intentionally excluded. Both paths use local mirror presentation
and 301 WebLinks.

| Task | Result and boundary |
| --- | --- |
| Change an inherited banner and article | Both paths show the changed branch value and body. A local mirror keeps its own title and empty local banner. |
| Update the static file and read a text document | The static marker changes without importing file bytes; plain text keeps its MIME type. External assets still require a separate transfer. |
| Unpublish the target | Article, mirror and managed WebLink become unavailable. Terra withholds the redirect, unlike the recorded MODX absolute URL to the unpublished destination. |

## Additional workflow checks

The [earlier eleven scenarios](modx-review.md) and [stage 75 review](review-75.md)
are historical. The following table distinguishes product tasks from matching
internal interfaces.

| MODX reference and task | Terra evidence | Remaining gap or deliberate difference |
| --- | --- | --- |
| [Custom resource classes](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/building-sites/resources/custom-resources.md): create a new type | A model constrains its template and publication fields. Stamp renders content through the named resource handler in `tests/smoke.py`. | Models remain documents. No custom tree controller, route processor or storage class. |
| [Before resource save](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extending-modx/plugins/system-events/onbeforedocformsave.md): reject an edit | A test guest vetoes updates, moves and schedule changes. The test checks the unchanged snapshot. | The veto gets IDs, not mutable resource objects. Changes must be made before submitting. |
| [After save](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extending-modx/plugins/system-events/ondocformsave.md) and [automatic publication](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extending-modx/plugins/system-events/onresourceautopublish.md): notify another system | Journal entries record committed edits. Publication visibility changes on time checks. | No post-commit extension delivery or timer callback. Flag changes and elapsed deadlines are different events. |
| [Custom manager pages](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extending-modx/custom-manager-pages/index.md): add a tool | Typed report forms and field suggestions run in isolated guests. Firefox applied the Stamp description to the editor without saving it. | No arbitrary client scripts or extension-owned persistence. |
| [Dashboard widgets](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/building-sites/client-proofing/dashboards/managing.md): customize staff views | Per-role content and schedule summaries, administrator extension cards. | Not a general drag-and-drop layout builder. |
| [Resource groups](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/building-sites/client-proofing/security/resource-groups.md): separate staff and visitor access | Tests cover manager branch denials, scoped API reads, visitor memberships and restricted downloads. | Manager and visitor accounts remain separate. Full workspace may expose tree labels. Public files are not private attachments. |
| [Cache partitions](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extending-modx/caching/index.md): invalidate cached output | `tests/replica.py` checks guest activation, deactivation and unpublishing on a second process. | Per-process page and fragment storage, shared revision and invalidation clock. No selectable partition engines or multiple writers. |
| [S3 media source](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/building-sites/media-sources/types/media-source-type-s3.md): reorganize a public bucket | Disposable MinIO checks reader denial, collision protection, same-bucket move and old/new URLs in `tests/minio.sh`. | No live AWS test. No cross-bucket move, recursive move or distributed file lock. |
| [Transport packages](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extending-modx/transport-packages/index.md): deploy and revert dependent functionality | Signed catalogs, explicit bundle provisioning and dependency group rollback. The smoke suite checks rejected stale approvals. | No arbitrary install scripts or content rows. Rollback swaps code, not provisioned elements. |
| [Upgrading](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/getting-started/maintenance/upgrading.md): switch CMS releases | `scripts/release.py` stages trusted local binaries and checks the prior slot and backup. Tests use disposable stand-ins. | No compatibility solver for CMS versions or automatic database downgrade. Rehearse restore and restart separately. |
| [VersionX (an Extra)](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extras/versionx/index.md): recover changes | Resource revisions and selective field restore; site-level snapshots include elements. | The comparison is not to core MODX. Independent element histories and deployment-file recovery still differ. |

## Deployment decision

See the [optimized mixed workload](load-104.md). Pilot a single writer with
representative data and a tested recovery plan. Do not extrapolate the loopback
run to concurrent editors on a production cluster. Prioritize reliable post-commit
events, independent element history and safer schema upgrades before widening
the extension execution model.
