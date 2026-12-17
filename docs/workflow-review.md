# Editorial workflow review

For the later public HTTP and import comparison see [live reference installation results](migration-fixture.md). Findings below describe the earlier revision only.

**Scope:** Terra revision [f3b5d10](https://github.com/whiterabbit1983/terra-cms/tree/f3b5d10) against the archived documentation snapshot. This is a source and documentation review backed by Terra integration tests, **not** a side-by-side run of both products. The sample is deliberately weighted toward differences. It cannot be converted into a percentage.

“Covered” refers only to the stated task. “Partial” means a related workflow exists but users need to adapt it. “Gap” means the stated task is not provided. Named functions below are in [tests/smoke.py](../tests/smoke.py); paths identify implementation reviews, not automated evidence of absence.

| workflow reference | Task to repeat | Terra result at review | Evidence |
| --- | --- | --- | --- |
| Resource tree | Move a page linked by ID; visit the old mirror and web link. | Covered for the four standard types. No installable custom tree resource classes. | import_check, resource_writes |
| Content types | Give an XML feed a suffix and a custom MIME type. | Gap. Rendered documents return HTML. Serving an uploaded file does not configure a page response. | src/main.rs: deliver |
| Context settings | Override a label for one subsite and move a branch across sites. | Partial. Ancestor overrides, languages and host routing exist. No independently administered context objects or context-level manager sessions. | src/site.rs, tests/smoke.py |
| Element files | Edit a bound chunk in the manager and inspect the deployed file. | Partial. Changes on disk are picked up. The reverse write is intentionally absent: deployment files are not writable from the manager. | import_check, src/site/elements.rs |
| Inherited fields | Set one banner on a parent and override it for one child. | Gap. Form defaults and inherited settings are not dynamic inheritance of TV values. | src/site/customize.rs, src/render.rs |
| Independent field output | Render the same input with a reusable date or image formatter. | Partial. Tags, modifiers and per-template chunks, not a separately configurable TV renderer. | src/render.rs, src/tags.rs |
| Form rules | Use a different profile for create versus update on one template. | Partial. Role/template tabs, labels and locks; no action-specific set switch. | src/site/customize.rs, team_access |
| Dashboards | Assign different dashboards to two editorial teams. | Gap. Administrators can hide built-in widgets locally, not assign group dashboards. | src/dashboard.rs, resources/js/manager/dashboard.js (current location) |
| Object permissions | Grant an editor a branch while denying a neighboring branch and its source. | Partial. Scoped policies and inherited category controls. No general object ACL matrix. Manager and visitor accounts are separate. | team_access, src/site/categories.rs |
| Media sources | Delegate a local folder and upload a file to a remote source. | Partial. Local and S3-compatible sources; no native FTP source. Public file URLs are not protected by editor ACLs. | extras, tests/minio.sh |
| Extension lifecycle | Install an extension that also provisions pages and a manager section. | Partial. Signed catalog, isolated modules, events, update and rollback; no general package provisioning of content or custom manager sections. | extras, src/packages.rs |

## Reproduction and follow-up

1. Build the sample extension with `./extensions/build.sh`, run `cargo test --locked` and `TERRA_TEST_WASM=1 python3 tests/smoke.py`. Repeat with `TERRA_TEST_REMOTE=1` for the signed catalog and run `TERRA_TEST_WASM=1 tests/minio.sh` for object storage. Only point TERRA_TEST_DATABASE_URL at an empty disposable database.
2. For a live comparison, record the exact reference release and enabled Extras. Start from a clean installation without Extras, then repeat separately with the site's actual Extras. Use equivalent role grants, two hostnames, a three-level tree, a restricted sibling and the same media fixtures.
3. For each task record actor, starting data, steps, response status/headers, persisted result after restart, and whether an extension was required. Include denied operations. Redact credentials and personal information. Mark differences from these documentation-based expectations, rather than silently updating the reference.
4. Before migration, rehearse a representative export, compare generated URLs, menus, API responses and access boundaries, and verify rollback. The included migration fixture is synthetic.

## Next implementation priorities

- Inherit selected TV values with explicit override and clear states. Do not copy restricted values to a public response.
- Separate create and update form rules. Preserve server-side locks and verify direct API writes.
- Add an allowlisted content-type workflow with collision checks for extensions and response tests. Do not allow arbitrary response headers.
- Group dashboards and extensible widgets; review permissions independently from widget visibility.

These are product tasks, not commitments to emulate a legacy runtime or to grant extensions unrestricted filesystem access. See the [living acceptance checklist](product-parity.md) for additional workflows.
