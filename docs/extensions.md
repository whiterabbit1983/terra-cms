# Extension packages

Build the example from the repository root with Rust, rustup and Python 3:

```sh
rustup target add wasm32-unknown-unknown
./extensions/build.sh
```

Upload `target/packages/stamp.json` in **Расширения**, enable Stamp and add `[[@Stamp]]` to a template. It outputs a greeting and appends a comment to the rendered page. The example's [source](../extensions/stamp.rs) and [manifest](../extensions/stamp.json) are standalone. For a new extension, create matching files in that directory and run `./extensions/build.sh name` without the suffix.

## Optional element bundle

See [component format 2](components.md) for variables, models, typed settings, example pages, theme registration and reviewed updates. Removal checks all installed dependents, including disabled ones, and named model or field bindings.

Include `"bundle":{"templates":{"Offer":"[[$Card]]"},"chunks":{"Card":"[[++label]]"},"settings":{"label":"Example"}}` in the package manifest before signing. Limit: 64 entries and 256,000 serialized bytes. POST `/admin/packages/provision` with `name` and site `version` to review. Repeat with the returned `approval` to commit. A changed package digest, changed revision or existing key requires a new review. This operation never enables the package.

## Administrative form

A manifest with a `section` event may declare `"form":{"hook":{"label":"Hook","kind":"select","options":["render","snippet"],"required":true}}`. Up to 16 controls, with ASCII alphanumeric or hyphen keys. Types: text, number, checkbox (1/0), select (1–32 choices). The initial input has `values:null`. Subsequent submissions pass a validated string map under `values` alongside the existing query, version and resource count. Values are transient and limited to 512 bytes each. Return the normal section report. The host never evaluates guest UI code.

## Contract

A package is a JSON object with name (1–48 ASCII letters, digits or underscores), version (1–48 characters), optional signed integer priority, events (array of exported names) and wasm (standard Base64). A matching name in an ordinary install replaces the previous package and disables it. The separate [coordinated upgrade](operations.md#coordinated-upgrades) and [group rollback](operations.md#group-rollback) commands explicitly review and activate a complete selection instead. Terra keeps one previous manifest and module in the database, swaps them on rollback and removes both versions on uninstall. Only install reviewed packages. Manual uploads and local files are not signed. For an authenticated channel use a [signed repository](operations.md#signed-repository).

### Catalog and dependencies

Set `TERRA_PACKAGE_CATALOG` to a trusted directory of built JSON packages outside public storage. For the demo, run `./extensions/build.sh`, then point the setting to the absolute path of `target/packages`. The catalog reads up to 64 JSON files, each up to 1,500,000 bytes. Use semantic versions such as `1.1.0`. The manager compares installed versions and selects a specific file by its Base64 SHA-256 digest. If it changes, refresh the list before installing. This guards against accidental replacement, not an untrusted publisher.

An optional `requires` map declares dependency version ranges, for example `"requires":{"Stamp":"^1.0"}`. Install and enable dependencies manually first. Activation checks the complete enabled set before committing. For individual operations disable dependents before disabling, updating, rolling back or removing a required package. Priority still determines callback order. Cycles cannot be activated one package at a time. A failed operation does not replace the live set.

Compile as a WebAssembly library without imports. Export linear memory as `memory`, an allocation function `alloc(i32) -> i32` and each callback as `(i32, i32) -> i64`. The host asks for a buffer, writes UTF-8 bytes and passes the pointer and length. The result packs the output pointer in the high 32 bits and byte count in the low 32 bits. Return valid UTF-8, not a NUL-terminated string. Each invocation gets a fresh instance, discarded after the return buffer is read.

| Export | Receives | Returns |
| --- | --- | --- |
| content | Sanitized page body | Replacement body |
| template | Template before tag expansion | Replacement template |
| render | Final HTML after legacy plugins | Replacement HTML |
| tv_validate | One raw field value or default, including empty strings | Return empty to accept, any text to veto the save |
| storage | Section input plus current state (string map) on explicit administrator save | Replacement string map, ≤128 keys of 1–128 bytes, ≤64 KiB JSON. Returned to section for validation before commit. |
| section | JSON: site version, resource count (`resources`) and operator `query` (up to 256 bytes) | Administrator-only report: JSON object with `title`, `columns` and `rows`. Up to 12 columns, 100 rows, 64 KiB. All cells are strings; each row must match the column count. |
| dashboard | Independent JSON input: version, now, active and published counts | Up to 16 lines of plain text, 4096 bytes total. Return empty to omit. Admin only. |
| snippet | JSON object with fields and args | Plain text, escaped by the host |
| editor | JSON with unsaved title and content (4,096 and 256,000 bytes) | Up to eight suggestions as a JSON list of {label, field, value}; field is title or description, 8 KiB total |
| resource | Named model handler: JSON with model, id, title, raw fields and content | Replacement Markdown (raw text for non-HTML formats) before the content hook |
| update | IDs of existing resources whose persisted fields change | Empty string to allow; nonempty to reject |
| move_resource | Existing IDs changing parent, slug, domain or format | Same veto contract |
| schedule | Existing IDs changing start or end timestamps | Same veto contract |
| after_commit | JSON with delivery id, committed version, Unix ts and changes (counts by audit action) | Empty acknowledgment; nonempty output or trap fails delivery without undoing a commit |
| save | Proposed site snapshot as JSON | Empty string to allow; nonempty to reject |
| upload | Library name or file path | Same validation rule |
| create, trash, restore, purge, publish, unpublish | JSON array of changed resource IDs | Same validation rule |

Validation happens before committing. Publication events reflect changes to the published flag, not wall-clock schedule changes. Render hooks also run on preview; cached responses skip them. Lower priorities run first; equal priorities use package name order. Each transformation receives the previous result. Snippets use the named package only.

Limits: 16 installed packages, 1 MB per module, 16 MiB guest memory, 8 million interpreter fuel units per invocation, 4 MB input/output. Fuel limits execution work, not elapsed time. Guests have no filesystem, network or system imports. Render hooks can produce active HTML and receive site data. A trap can stop rendering or reject a write; disable the faulty package from the manager. Remove snippet references before uninstalling.
