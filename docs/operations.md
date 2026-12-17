# Operations

[User guide](guide/README.md) · [Руководство пользователя](guide/README.ru.md) · [Upgrade checklist](guide/operations.md) · [Current tree limits](tree-next.md)

**Upgrade from 345:** stop all nodes, verify the backup and apply tree-parents and tree-children on the writer. Start the writer first: it verifies or populates the derived parent table before serving requests. Budget extra startup time for large sites. Drain reviewed jobs before switching binaries. Old search checkpoints rebuild automatically. [Tree and index details](tree.md).

**Upgrading from stage 330:** stop all nodes and verify backups. Apply media-blobs and archive-digest-index on the writer before restarting replicas. Use the matching backup tool: empty inline archive bytes can now refer to shared objects. Keep TERRA_MEDIA_KEEP unset for unlimited retention. See [offline PostgreSQL checks and optional destructive retention](scaling.md).

**Upgrade from stage 315:** stop writer and replicas and verify a matching backup. Apply the additive search-checkpoint and media-history migrations on the writer before restarting replicas. Restore a matching database backup for rollback. See [storage](storage.md) for optional lazy sources, warm search and offline SQLite verification. Archived images and search excerpts may contain non-public data; restrict database and backup access.

[English](../README.md) · [Русский](../README.ru.md)

## Document storage and service probes

See [architecture notes](architecture.md). Before upgrading, drain queued operations, stop all nodes and back up. Apply the appended document-bodies ledger step once on the authoritative writer, then start matching replicas in check mode. Older binaries and backup scripts must not operate on the new format. A rollback needs the matching backup. Do not remove unreferenced-looking sources; retained resource history can still require them.

Check GET /account/ready directly on each node. Expect 204 and X-Terra-Role writer or replica, never promote a node automatically. Use a probe timeout longer than three seconds. Prefer sustained failures over a single 503 during a commit. Restrict probes at your proxy. The writer is still the only endpoint for authenticated workflows and deliveries. After restoring a backup, inspect possible duplicate notifications before allowing outbound mail or webhooks.

## Community account upgrade

Stop writes, drain jobs, back up and apply the appended visitor-profile, signup-data and signup-mode steps before starting matching writer and replica binaries. Use strict schema checks afterwards. Existing accounts start with empty profiles. Keep registration closed until you have checked all wildcard member branches; automatic admission opens them to any successful applicant. Send forms and signed-in traffic to the writer. Profile values, outstanding applications, confirmed addresses and private form attachments need database and backup access controls.

## Server workspace and queue

See [server table and jobs](table.md). Apply the append-only grid-jobs schema step on the single writer before bringing up replicas. Do not mix binaries. Pending jobs contain proposed edits and the initiating login's public handle. Protect database exports. Check the queue before upgrades and backups; cancel outstanding actions or wait for completion. Restored backups without active sessions cannot authorize their old queued writes. On interruption inspect the version and audit trail before scheduling any replacement. A running operation cannot be cancelled. Review approvals created before the filter-aware digest change must be regenerated.

## Resource table operations

The [administrator table](grid.md) reuses the site write lock, existing immutable page versions and account preferences. No schema change. Back up before large moves and inspect visitor boundaries, manager policies, links, automatic redirects and publication windows. A review is not a reservation. Repeating the request with its approval performs a new validation; after an ambiguous failure check the current version and audit records rather than retrying blindly. Large reviews and historical reads hold the single writer lock. Use the compact response for scripted confirmations and refresh the full workspace before making other edits.

## Template and query deployment

Review stored sources for the new leading Extends and Params declarations, Slot tags and :use modifiers before deployment. No schema change is needed. Deploy the same binary on all nodes. Check representative pages and public access before enabling new layouts: argument validation occurs at render time and malformed values can make a page fail to render. Select all referenced chunks and templates explicitly during component transfer. See [query syntax and limits](queries.md).

## Resource and URL deployment

[Resource properties and SEO](seo.md) use revisioned page metadata and optional site-wide slug_rules. Back up before upgrading; do not mix writer and replica versions. No database migration is needed for these properties. In the full workspace, suggestions are enabled for new pages by default. Automatic 301s are **off** by default. Before enabling, review existing paths, proxy rules and downstream caches. Use preflight to inspect proposed element.redirect and resource.seo audit entries. Check the URL with a fresh client; even after removing a rule, previous clients may retain permanent redirects.

## Staff policy deployment

Back up before applying the additive staff-profiles, staff-groups, staff-access and staff-cover steps. Existing accounts default to no group restrictions, no session cap or substitution, and no extra approval roles. Apply with the writer before restarting replicas. These settings live outside site revisions and configuration exports. [Staff operations and recovery boundaries](staff.md)

## Deployment of components

Read [components and themes](components.md) before importing. Keep a backup before updating templates used by public pages. Package rollback does not revert site revisions, and restoring a site revision does not roll back guest binaries. Deploy the same application version on all nodes before installing format 2 packages.

## Manager workspace

See [workspace checks and source layout](review-180.md). Use one compatible binary across the deployment and apply the additive manager-preferences schema step before starting replicas.

At 850 CSS pixels and below, temporary navigation closes on selection without overwriting the desktop layout. Large controls, stacked fields and scrollable tabs target smaller viewports.

Recording is off by default. Clean full-editor navigation updates an account-specific reference list. Stop and clear are separate. Concurrent browser windows can replace each other's lists. This is not an audit log.

The Favorites panel stores up to 16 references in its own manager_tabs position range. Pin the current target in a clean workspace or pick a tool. Tool shortcuts are filtered by current UI visibility and never grant rights. Saving replaces the list.

Ctrl+K retains site search and lists accessible navigation commands. Prefix with > for commands only. Arrow Down and Enter select. Results show the first 100 matching content items. Cache clearing and import are excluded.

Arrow keys, Home and End move focus within navigation, tree buttons or open tabs. Enter activates focused buttons. Alt+1 temporarily reveals collapsed navigation. Dialogs retain their own keyboard handling.

The header toggle remembers sidebar visibility without changing width or placement. The live editor stays mounted.

Full manager layout offers 270 or 350 pixel navigation on the left or right above 850 CSS pixels. Smaller screens use a single column.

Use the Dark theme toggle in the full workspace. Theme choices affect manager controls only, not public templates or the preview iframe.

POST /admin/desk prefer stores one allowlisted preference for the signed-in manager. The language switch reloads a clean workspace. Explicit lang=en or lang=ru overrides the stored setting. Revoking the account removes preferences.

Append &lang=en to workspace, elements, tree, sections or table mode. The manager and sign-in assets use explicit @@key@@ placeholders from resources/ru.json and resources/en.json. Add the same key to both catalogs, use literal plain text safe for embedded HTML and JavaScript, and run tests/layout.py and tests/browser.py --engines. Never translate stored data. Server validation, guest pages and extension-provided text may still be Russian. See [production staging and data retention](guide/release.md).

src/interface.rs assembles manager views; src/public.rs handles public responses, caching and error pages. Route registration and the writer commit path remain in main.

Manager scripts use separate files for blocks, fields, page controls, sources, editorial, collections, profiles, contexts and customization. They share the original manager scope.

Each view embeds its matching stylesheet at build time. No static server or external stylesheet URL is needed.

The eight embedded HTML views live under resources/views. Rebuild after edits; stored site templates are independent.

## Local setup

Use Linux or macOS with Rust 1.99+, Cargo, a C compiler, OpenSSL and a POSIX shell. Run `./start.sh` in the project directory. This calls `./setup.sh` and `cargo run --locked`. The first build can take several minutes. Manager assets are embedded at compile time. Run exactly one writer per database. Additional processes must use the dedicated [public page replica](#public-page-replicas) mode.

The setup script creates missing files only. On the first connection to an empty database, the application seeds it from `storage/site.json`, initially a copy of `demo.json`. Changes to the seed do not affect an existing database. Back up before upgrading. Existing local databases are reused.

### Resource storage upgrade

Stop the old application and back up the database before upgrading. The first launch migrates the retained legacy snapshots in a single transaction. It keeps the old `revisions` table intact but does not update it. Do not mix old and new binaries on a database. Roll back using your backup. Each new site commit stores configuration and page order; only changed resources get new rows. Page versions survive expiration of the latest 50 site commits. The manager hides history from previous uses of a purged ID. Historical database rows are not physically erased by purging; plan retention and backups accordingly.

The default location is `storage/terra.sqlite`. To start with a dedicated PostgreSQL database instead, set `TERRA_DATABASE_URL` in the environment or private `.env` before launch. Example: `postgres://terra@127.0.0.1/terra`. Allow table creation in an empty schema. Use a protected connection and keep credentials out of version control. Switching databases does not migrate records: export a snapshot first and import it into the new site. Accounts, images and packages must be handled separately.

## Package catalog

Configure a private, operator-maintained `TERRA_PACKAGE_CATALOG` directory as described in [extensions](extensions.md#catalog-and-dependencies). Do not share it with a writable file source. Package versions and rollback state are stored outside site snapshots. Back up the database before upgrades.

## Public file sources

Set `TERRA_FILE_SOURCES` to a JSON object and restart. Example:

```sh
export TERRA_FILE_SOURCES='{"press":{"path":"/srv/press","writable":true,"writers":["editor"],"readers":["viewer"]},"archive":{"path":"/srv/archive"}}'
```

Use existing, non-overlapping dedicated directories. Names use ASCII letters, digits, hyphens and underscores, up to 40 characters. Administrators can browse all sources; even administrators cannot write without `writable`. Writers may manage all files in that source regardless of resource groups. Read and write permissions govern the manager only. **All these files are public** at `/files/{source}/{path}`. Only grant write access to trusted publishers. Source definitions are separate from snapshots. Back up these directories separately.

### S3-compatible buckets

Use a dedicated bucket instead of `path`. Supply credentials only through private environment variables. Example `TERRA_FILE_SOURCES` value:

```json
{"assets":{"s3":{"endpoint":"https://s3.example.org","region":"us-east-1","bucket":"public-assets","access_key_env":"ASSETS_ACCESS","secret_key_env":"ASSETS_SECRET"},"writable":true,"readers":["editor"]}}
```

The application uses path-style S3 requests. Grant only ListBucket and GetObject plus PutObject and DeleteObject if required. The bucket itself need not allow anonymous access: Terra serves supported objects publicly. Never reuse a private bucket. HTTPS is required except for a local test endpoint at `http://127.0.0.1:PORT`. Uploads require conditional creation (`If-None-Match: *`); existing objects are not replaced. Folder names are inferred from key prefixes. No empty folder creation, folder rename or recursive delete. Use `tests/minio.sh` for an isolated integration run with Docker, AWS CLI and curl.

### Local mounts

Use a dedicated **public** directory for `TERRA_MEDIA_MOUNT` if enabling an external media source. Mount remote storage at the OS level first. The external source is read-only through the manager; all supported files are publicly downloadable. Never point it at the project, private documents, a home directory or a secrets directory. The writable tree is `storage/public`. Paths use letters, numbers, underscores, dots and hyphens, with no hidden segments. Uploads are limited to 1 MB; public file reads to 16 MB. The file manager accepts JPG, PNG, GIF, WebP, PDF, TXT, MD, HTML, HTM, CSV, MP3 and MP4. File-backed pages read UTF-8 TXT, MD, HTML or HTM files up to 1 MB from any configured public source and apply the usual body sanitization. The underlying file is public even if the page is a draft. Non-images download as attachments. The image library stores separate public records at `/media/{id}`.

## Editorial forms and visitor access

- Form profiles belong to the site snapshot and are configured by administrators. The template-specific profile takes precedence. Existing pages retain their values. Field locks are enforced on page saves, full saves and bulk actions; template changes respect both profiles. Required TV checks apply to changed, published, non-trashed pages. Administrators bypass form rules. Use policies for access control, not hidden controls.
- Reserve `/account` at each domain root. Before upgrading a site that uses this address, rename that resource. The visitor login and manager login use distinct credentials and session entries. Signing in or out rotates the session and CSRF token; reload forms in other tabs after preserving any edits.
- Visitors use separate accounts created by administrators or through [optional registration](community.md). Membership names are case-sensitive. An empty audience inherits the parent rule. A single `*` requires any signed-in visitor. Within a list of groups, any match suffices; across multiple restricted ancestors every rule must pass. Managers do not automatically have visitor access.
- Anonymous requests for a protected page receive a sign-in form (401). Signed-in visitors without the right membership receive 403. The server checks membership on every request. Signed-in responses bypass the shared cache. Never configure a proxy to cache authenticated pages. Navigation, translation links, ID references and mirrors honor the publication view. Handwritten links and public files are not filtered.
- Private attachments are stored in the database, outside public sources and snapshot exports. Only administrators manage them. Use the same extensions as public files, with a single filename (no spaces or directories), up to 1,000,000 bytes. Each file requires one or more explicit visitor groups, not a wildcard. The URL `/account/download/{id}` checks visitor membership on every request and returns 404 for missing or unauthorized downloads, including manager-only sessions. Do not cache this route. Downloads are attachments, not inline previews. Revocation cannot recall copies already downloaded.
- Membership changes are independent of site history; restoring or importing a site can replace its page restrictions. Review access before saving a restored snapshot. Treat storage/public, mounted files and the media library as public, including source files for file-backed pages.

## Media previews

See [image library operations](media.md) for virtual folders, optional optimized URLs, copy editing, replacement checks and timings. Apply the additive media-folders, media-meta and media-info steps before starting replicas. Store a tested database backup before overwriting originals. These operations are independent of page review and revision history.

New public library uploads are decoded before acceptance. The 1 MB per-file limit still applies. Maximum width and height: 8192; decoder allocation budget: 96 MiB; two simultaneous decoding slots. Each upload stores the original and a proportional PNG preview within 320×320 without upscaling. `/media/{id}/thumb` falls back to the original for legacy uploads. Deleting a media record also deletes its preview. Gallery references do not prevent deletion. Multiple uploads commit independently.

A leading `!` on an evaluated template tag suppresses insertion into the shared page cache. This is page-wide, not fragment caching. Nested argument values are limited to scalar tag substitutions; chunk depth and tag count limits also apply to loops.

## Form layouts

`forms[role:template].layout` maps TV names to `{tab, label, order}`. Position is an integer from 0 to 65535. The optional core sequence orders six principal page controls separately. Hidden fields are excluded before grouping. Tab changes do not bypass server-side locks.

## Branch settings

`context_settings` maps page IDs to key/value maps. The nearest ancestor including the page wins. Empty values are intentional overrides. Mirrors use their own location. Only administrators edit these values and they may appear in public markup; never store secrets.

## Public dictionaries

Store locale names in lowercase, e.g. `en-gb`. Values are plain text up to 16 KiB, not executable markup. Missing keys resolve to an empty string. This is public site localization, not a manager language switch.

## File-backed elements

`TERRA_ELEMENT_ROOT` defaults to `storage/elements`. Keep it outside public roots. Only trusted deployment users should have filesystem write access. Use `.html` for templates/chunks and `.rhai` for inline scripts. Up to 64 bindings, 1 MB per markup file, 16 KiB per script, 4 MB combined. Bindings, not file contents, are versioned. Back up files separately. All bindings are checked on save. When bound, the shared page cache is bypassed and a missing dependency may cause a rendering error. Deploy changes atomically.

## Redirects and error pages

The public page handler accepts exact ASCII paths without query strings, reserved prefixes or trailing slashes. Supported codes: 301, 302, 307 and 308. Only accessible same-host destinations resolve. Managed pages take precedence; 401 keeps the login form. Custom error pages retain the status code and fall back to a plain response if rendering fails. API and file routes are separate.

## Dashboard

The administrator dashboard reports committed data. Published counts refer to the flag, not current visibility. Public page requests, cache hits, 404 and 5xx counters are in memory since process start, not unique visitors. The browser stores only hidden widget preferences.

## Diagnostics

The administrator-only diagnostics panel retains up to 500 incident groups. It records fixed error messages for page rendering, previews, element binding checks, package operations and site writes. No query strings, credentials or body data are included. Failure to record falls back to stderr. This complements rather than replaces application and web-server logs.

## Scheduled maintenance

The server polls a database-backed queue every two seconds. Up to 100 active tasks, with at most a year of advance scheduling. Fixed intervals use elapsed seconds, not calendar time. Missed intervals coalesce on restart. Failed runs retry after 30 seconds up to three attempts, then require manual retry. A running task interrupted by shutdown is eligible again after five minutes. Only idempotent built-in tasks are accepted, with at-least-once delivery. Completed and cancelled rows are pruned on scheduling. The worker runs with the serving process; no arbitrary commands or external job submissions.

## Offline backups

Stop Terra and freeze writes to all sources. Run the trusted native executable from the stopped site root. Export the same storage variables used by the server; the utility does not parse .env. Use a private destination outside the project, all served roots and all source directories.

```sh
terra backup create /private/site-01 --confirm
terra backup verify /private/site-01 --confirm
terra backup restore /private/site-01 /private/rehearsal --confirm
```

Default: storage/terra.sqlite; use --sqlite PATH for other local databases. For PostgreSQL use create PATH --postgres with matching pg_dump, pg_restore and createdb in PATH and standard libpq PGHOST, PGPORT, PGUSER, PGDATABASE and protected password file. Set PGDATABASE explicitly to the source during creation and to a **new** simple database name for restore. Use a dedicated database with Terra tables in public. Restore creates a fresh database and imports as the connecting user without original ownership or grants. A failed operation may leave a database requiring manual review. Never restore an untrusted dump.

The directory includes database content (accounts, packages, media, private files, recovery copies and jobs, but not active logins or pending mail codes), storage/public, file-backed elements, configured catalog and filesystem sources. For each S3 source freeze and sync a separate local mirror first, then supply --mirrors '{"NAME":"/private/mirror"}'. Remote completeness is the operator's responsibility. Symlinks and special files are rejected. The SHA-256 manifest detects accidental file changes, not malicious replacements. Encrypt and authenticate backups separately. Keep application release, configuration, owner key, certificates and secrets separately in secure storage.

Reinstall the matching release into the new directory, run setup.sh for fresh secrets, reconnect the restored database and remap sources/NAME, storage/elements and catalog before serving. Upload mirrors to new private test infrastructure, not live buckets. Isolate outbound traffic; review jobs, extensions and accounts (including potentially reactivated old passwords) before startup. Check admin login, history, private downloads, page rendering and tasks on loopback before switching over. Rotate credentials and reinstate production controls before exposing the restored site.

## Resource management API

Use HTTPS, a dedicated least-privilege manager, a cookie jar and JSON. Do not use the owner key. Base path: /admin/v1. GET /session returns csrf and user (null before login). Send X-CSRF-TOKEN on POSTs. POST /login with {"password":"…"} and fetch GET /session again after session rotation. POST /logout with {} to end the session. Standard manager revocation, audit, login expiry and role restrictions apply. Never cache session responses or log request bodies.

- GET /pages?limit=25&offset=0 lists readable pages in storage order, with version and next offset (null at end). Optional parent ID, deleted=true for trash, limit 1–100. Supply version on subsequent pages; restart on 409. GET /pages/ID returns {version,page} or 404 for inaccessible and missing records.
- POST /pages with the detail response plus "action":"save" replaces that full resource, not a partial patch. For creation use a fresh positive ID and an existing parent. Preserve unknown page properties. **An edit of published content can go live immediately.**
- For an atomic batch use {"version":42,"action":"batch","ids":[3,4],"command":"unpublish"}. Other commands: publish, move (add parent), trash, restore. To reorder use {"version":42,"action":"place","id":4,"target":3,"position":"before"} (also after or inside).
- A successful write returns the new version as a JSON number. 401: sign in, 403: insufficient permission, 409: refetch and reconcile, 422: correct validation or event errors. There is no automatic rebase. Errors need not be JSON. The API does not provide permanent access tokens or administrative configuration endpoints.

## Signed repository

On a separate signing host with OpenSSL 3, keep the private key offline:

```sh
umask 077
openssl genpkey -algorithm ED25519 -out publisher.pem
terra catalog sign publisher.pem index.json '["reviewed/stamp.json"]' --confirm
```

Pin the printed raw Base64 public key via TERRA_REPOSITORY_KEY over an independent channel. Publish only index.json and set TERRA_REPOSITORY_URL to its absolute HTTPS URL. The remote catalog replaces the local one; no fallback or redirects. Plain HTTP is permitted only on 127.0.0.1 for testing. Listing and selecting both fetch and verify the full signed payload (10 seconds, 8 MB, 64 packages). Each embedded package is covered by the signature and selected by SHA-256. A changed package requires fresh selection. The builder creates a new file valid for 24 hours; republish before expiry. Servers reject future issues and lifetimes over seven days. Maintain accurate clocks. Replay of a still-valid catalog is possible. Revocation and key rotation are manual. Direct administrator uploads and local catalogs remain trusted unsigned channels, not a signature-enforcement policy.

## Snapshot and cache costs

Startup and history reads decode one resource row at a time and reorder the decoded pages using a position index. The editor groups children by parent before drawing the tree. Anonymous HTML hits use shared bytes keyed by host and path before constructing the publication view. Site version, package generation and scheduled publication boundaries invalidate entries. The 32 MB accounting includes key bytes and a fixed allowance per entry, not an exact process memory bound. Authenticated visitors bypass this cache. All pages are still resident and the manager still fetches the complete snapshot. Use a single application process per database.

## Inherited TV values

Set binding to `inherit`. A local field wins even when empty. Without one, the nearest visible ancestor with an explicit value and matching TV template supplies the value. Lookup stops at a domain root, non-visible parent or after 32 hops, then uses fallback. Mirrors follow the source. Values are resolved when rendering, not copied into page records. Required-field validation uses the effective value when editing a page; parent edits do not rewrite descendants.

## Dynamic text defaults

Text and textarea TVs accept `title`, `slug` or `setting:KEY` as binding. Settings use the source page's branch, then global settings, then the field fallback. Missing and explicitly empty values differ. Settings are public template data, never server secrets. Substituted strings are not parsed as template code. No SQL, arbitrary file reads or expression evaluation.

## TV display formats

Optional `output` is applied to template data before tag modifiers, never to the saved value or validation. Dates: `dmy` or `mdy`; image: `thumbnail`; resource: `title` (visible targets only); checkbox: `yesno` (Russian labels); multiselect: `commas`; text, textarea, select and radio: `upper` or `lower`. Empty inputs remain empty. No raw HTML output.

## Action profiles

Keys may have a `create/` or `update/` prefix. Resolution: action + role + template, action + role, role + template, role. The first match replaces, rather than augments, other profiles. Include every lock you need. The committed page ID determines the action even for API writes. Existing records keep their content when changing templates. Creation defaults never refill saved fields.

## Page output types

Administrators set `format` to `default` (extensionless HTML), `html`, `txt`, `xml` or `json`. Only the final segment gets a suffix. Roots, web links and custom error pages require the default. Non-HTML responses include nosniff and a restrictive sandbox. For text, XML and JSON the body placeholder inserts the source without Markdown processing; preview shows escaped text. Provide a suitable template: changing the format does not convert HTML, validate XML or JSON-escape arbitrary fields. Invalid rendered JSON fails closed. Check final output including plugins. Map retired paths separately.

## Role dashboards

Administrators assign `content` and/or `schedule` per manager role. An empty selection removes access. Save the workspace and reopen the manager. The server filters resources before counting and sorting. Staff endpoints never return administrator history, account statistics, package details or process counters. Browser visibility preferences are cosmetic.

## Extension dashboard cards

Enabled packages with a dashboard export may contribute one plain-text widget each. Only the administrator dashboard calls this export. The server sends aggregate counts, not account or page data. Failed widgets are isolated from the remaining cards. See [the extension contract](extensions.md).

## Editing deployment files

Disabled by default. Set `TERRA_ELEMENT_WRITE=1` only for a dedicated private element directory where administrators are trusted to deploy markup and scripts. Save the binding first. Reopen the element, choose Open file and explicitly confirm writing. Reads and writes require an administrator and a committed binding. Checks site version, source digest, sizes and script syntax. All current bindings must be readable. Uses a sibling temporary file and atomic rename (new file owned by the service, mode 0600 on Unix). Do not use symlinks, shared mounts or simultaneous external writers. The digest check is not a distributed lock. Keep an independent backup: no autosave or capture of edits outside Terra. Changes affect all bindings to the same file.

## Manager context boundaries

Custom policies may specify `contexts`, a list of domain-root resource IDs (1 is the main site). Missing or empty means all contexts. Scope intersects group grants; `read_all` bypasses groups only inside allowed contexts. Language changes are not security boundaries. Reassign roles before removing domain roots. The manager tree may still expose titles and structure. Global sources, account grants and rendered public pages are not isolated tenants.

## Domain profiles

The Contexts tool creates a draft domain root or registers an existing first-level page. Set DNS and trusted Host routing separately. A disabled context keeps its domain reserved but prevents public route resolution. Preview remains available. Isolation stops branch settings and TV setting bindings at the domain root without falling back to global settings. Removing a profile keeps the domain and pages but restores inherited settings and routing. Accounts, content storage, extensions, templates, media and manager login remain shared. This is not tenant isolation.

## Two-factor authentication

Generate a dedicated 32-byte key once (`openssl rand -base64 32`). Supply as `TERRA_MFA_KEY` via a private environment, outside the database. Keep an independent secured backup. Do not rotate without re-enrolling accounts. Missing or incorrect keys do not silently turn protection off. Use HTTPS and synchronized clocks. Rate-limit sign-in and enrollment at the proxy.

Enrollment is optional for managers including the owner, and visitors. Use the current password and manually enter the displayed secret into a TOTP app (SHA-1, six digits, 30 seconds). Confirm within five minutes. Enrollment ends all prior logins. The confirmation step cannot be reused for sign-in. Login JSON accepts `code`; at most one adjacent step of clock skew, five failed codes per minute per account. Password reset alone does not remove the factor. The emergency code displayed once can replace a TOTP code alongside a valid password, removes the factor and revokes existing sessions. Re-enroll immediately. Protect backups from replay of old credentials and emergency codes.

## Focal crops

Administrators can generate square (up to 256×256) and wide (up to 960×540) PNGs for a library image. Select the focal position with a click. Stored percentages are clamped to available crop bounds. Originals and standard thumbnails remain unchanged. The two public URLs `/media/ID/crop/square` and `/media/ID/crop/wide` exist after generation and disappear on deletion. Regenerating replaces both outputs. No on-demand resizing by public clients.

## Dependency plans

For a new catalog package use **С зависимостями**. The resolver tries newer compatible releases first with bounded backtracking (4096 steps). Existing enabled versions are pinned. It will not replace or activate installed packages; resolve incompatible or disabled dependencies manually. Cycles, missing dependencies and more than 16 installed packages fail. The server recomputes the plan and verifies the reviewed fingerprint before committing all new packages together. Enable them in the listed order. Direct installation and replacement remain separate actions.

## Lightweight manager tree

Use `/admin?tree` to browse and `/admin?workspace` for the full editor. The lightweight view is the default above 250 resources. GET `/admin/v1/tree` takes parent (0 for accessible roots), offset, version and optional title or #ID query q. It returns up to 50 entries (ID, title and child indicator) and next offset. Readable children of hidden parents appear at the virtual root. Opening a resource fetches just that record. Quick edit saves the title and, for documents, body without downloading the workspace. Opening the full editor loads the working snapshot. The server retains the site in memory and builds role-specific branch indexes.

## Mirror presentation

A symlink with `mirror_local: true` uses its own ID, title, template, translations and TVs. The body still comes from the resolved document or file. The default remains source presentation. Both modes check the full reference chain and use the destination context. Resource locks and publishing grants apply.

## Web link status

`redirect_status` defaults to 302. A non-default status is valid only on a web link. Choose permanent codes carefully. The managed target must remain visible; the redirect code never overrides access or publication checks.

## Search metadata

`[[Seo]]` emits title, description, robots directives and Open Graph title, description, URL and image when configured. Title defaults to the current page title. Canonical and image URLs require absolute HTTP(S). Fields are escaped, never evaluated as tags. Mirror metadata belongs to the URL being viewed. Existing templates must opt in. Hiding SEO in form rules also locks writes.

## Crawler files

Configure an exact origin such as `https://example.org` without path or trailing slash. Empty disables generation. Matching uses the configured hostname, not arbitrary request headers. The root must be public. The sitemap uses the anonymous publication view, excludes web links and noindex pages, and is limited to 50,000 URLs and 50 MB. Robots rules are public instructions, not access control. Existing resources or redirects at those paths must be moved first.

## Resource lists

See [template examples](tags.md) for resource lists. Read-only; no raw SQL or cross-context selection.

## Nested menus

See [template examples](tags.md) for nested menus. Up to 16 levels and 1,000 items per menu.

## Breadcrumbs and pagination

See [template examples](tags.md) for breadcrumbs and pagination. Numbered links replace the query string. Query requests bypass shared caching.

## Public search

See [template examples](tags.md) for public search. Substring search without stemming or external indexing.

## Public form builder

See [template examples](tags.md) for public form builder. Intake is public by default even if the form is placed on a private page. See [verified access, small attachments and retention](community.md). There is no built-in CAPTCHA.

## Asynchronous intake

See [template examples](tags.md) for asynchronous intake. No background retries or offline storage.

## Submission inbox

With SMTP configured, set `TERRA_FORM_NOTIFY` to one operator-controlled email address. Notifications contain a form key and receipt only. Invalid addresses or absent configuration disable delivery. The sender is the configured SMTP identity, never a visitor. Configured alerts enter the durable delivery queue with the submission. Delivery is at least once on success; retries may produce duplicates. Recovery codes remain transient. Inbox reads and deletions are audited by receipt. Protect the database, use TLS and remove stale entries manually or set [retention_days](community.md) and schedule prune; deletion does not erase backups.

## Collection views

See [template examples](tags.md) for collection views. Up to 100 rows per field, without nesting.

## Child resource table

Choose **Дочерние страницы** in a parent editor. The table shows accessible direct children in groups of 25. Search by title, ID, slug or template and filter by the publication flag, not the live schedule. Selection survives filtering. Review the selected count before confirming an immediate batch operation, particularly a move or recursive trash. Save local edits first.

## Page blocks

See [template examples](tags.md) for page blocks. The four basic types can be combined with custom sections, nested groups, columns and shared placements. See [layout and library instructions](guide/design.md).

## Walks showcase

The alternative [Walks seed](walks.md) is intended for a fresh, disposable installation. Do not copy it over working data or use real contact details.

## Visual editing

In the visual editor select text for links, or set a caret before opening the image picker. Use HTTP(S), root-relative or fragment links. Visual edits store HTML rather than the original Markdown. Formatting, undo and redo use browser editing commands; check the sanitized public preview before publishing.

## Custom block sections

See [template examples](tags.md) for custom block sections. Changing or deleting a schema requires migrating existing blocks first.

## Nested column layouts

See [template examples](tags.md) for nested column layouts. At most two layout levels and 100 total entries per field, including containers.

## Shared block library

Administrators can add, replace or remove sets in a blocks TV. In the full workspace use **Save all** for library edits. The server table can also review and commit a replacement of an existing shared set independently. Other staff can insert copies. Sets are shared with all manager roles, not restricted to the source page: never save private material. Up to 64 named sets and 2 MB combined. Migrate or remove affected sets before changing a field schema.

## Named crop presets

Administrators can add up to eight presets under Media, using lowercase ASCII keys, digits and hyphens. Width and height must each be 16–1920 pixels, total area at most 4 MP. Save the full site to queue previously cropped images. Select a focal point manually for uncropped images. `/media/ID/crop/banner` serves a previously generated PNG. Small inputs are not enlarged. Changed dimensions take effect on regeneration, not on request. Removing a preset hides the URL; stale bytes remain until regeneration or deletion.

## Responsive images

Choose **Адаптивный HTML** in Media. Paste the generated picture element into a template or chunk, fill alt and adjust sizes for your layout. New JPEG and PNG uploads create lossless WebP candidates at up to 480, 960 and 1440 pixels wide, capped at 1920 high and never enlarged. Descriptors use actual widths. Original files remain available for fallback. No automatic backfill, conversion of GIF/WebP or public resizing. Lossless variants can be larger than originals.

## Site preferences

Under **Параметры сайта**, administrators can describe up to 256 existing or new settings with text, multiline, checkbox, date, number, color or library image controls. Save the full site. The same key remains available through `[[++key]]`. Required means a nonblank value at global level and for every explicit override, not a guarantee of inheritance in isolated contexts. Remove a type to retain a plain setting. Never store secrets here.

## Translation workspace

See [template examples](tags.md) for translation workspace. Translations are manually maintained. No automatic language detection or machine translation.

## Indexed word search

See [template examples](tags.md) for indexed word search. One million indexed token occurrences, up to 128 bytes per token. Larger sites should use plain search or an external engine.

## Catalog filter builder

See [template examples](tags.md) for catalog filter builder. TV options are public filter labels, not dynamically computed counts.

## Moderated comments

See [template examples](tags.md) for moderated comments. Flat premoderated discussions without replies, notifications or guest posting.

## Extension sections

Open **Разделы расширений** and select an enabled package with the `section` event. The [extension contract](extensions.md) defines a text-only table. The guest receives no session, page content or database handle. Queries are sent to the extension, so never enter secrets. The bundled Stamp example returns a static report.

## Lightweight element editor

Open `/admin?elements`. POST `/admin/v1/elements` with a manager session and CSRF header. `list` takes `offset` and `query` and returns up to 50 keys, `read` takes `key` such as `chunks:Footer`, `save` takes `key`, `source` and the read `version`. Writes use normal whole-site validation, event hooks, revision and conflict handling. Hidden and file-bound entries are omitted. Use the full editor for creation, removal, categories and file bindings.

## Large snapshot lookups

Committed snapshots index page IDs and paths. Clones discard derived route data; publication, target and audience rules still apply. The shared link table is lazy and disabled if any page has visitor restrictions or publication dates. The first request after a revision may cost more. The manager tree, full saves and some lists still traverse all resources. Each process has its own cache; replicas coordinate invalidation, not cache contents.

## Scale and workflow review

See the [follow-up report](review-75.md) for isolated migration replay, benchmark commands, workloads and limitations. Do not extrapolate these development measurements to production capacity.

## Quick resource editing

Visit `/admin?tree`, select a page and choose **Быстрая правка**. Only the selected resource is transferred for editing. Saving applies immediately, including to published documents. A stale save returns 409 and keeps local text. Copy edits before reloading. The full editor remains available for fields, preview, recovery copies and publishing.

## Indexed tree pagination

`/admin/v1/tree` accepts `limit` (1–100, default 50), `offset` and `version`; `total` counts only matching readable entries. The role index is built on demand for each revision and limited to eight roles. Hidden parents produce virtual roots. Text searches still scan readable titles.

## Incremental search updates

A warm index is shared across revisions with unchanged searchable data. Up to 256 modified, deleted or added documents trigger a copy of the postings, removal of obsolete entries and selective retokenization. Larger changes rebuild lazily on the next stem query. Publication access is evaluated at read time.

## Fragment caching

See [template examples](tags.md) for fragment caching. 8 MB total; up to 256 KB per fragment including overhead. Anonymous queryless requests only; disabled site-wide for branch restrictions, schedules and bound deployment files.

## Per-page cache lifetime

Administrator setting **Кеш, с**: blank uses normal page and fragment policies, zero bypasses both, 1–86400 limits whole-page reuse and disables fragment reuse. A TTL cannot override earlier publication boundaries, commits, extension changes or a dynamic tag. Expired entries are reclaimed on access or cache reset.

## Document models

Under **Типы документов**, assign a template and up to 32 compatible TV keys. Choose the model on the document. Administrators can reassign existing pages; editors can select models when creating documents. Drafts may omit required values. Published pages require nonempty effective values. Use the `model` argument of Resources or Catalog to filter by key. Remove dependencies before deleting a model.

## Extension element bundles

After package installation, an administrator can inspect and separately confirm its element bundle. Any name collision aborts the entire import. Only accept trusted template code: imported elements are regular site content, visible even if the package is disabled. Rolling back or removing the package does not delete elements. See [the extension contract](extensions.md).

## Extension report forms

In **Разделы расширений**, select an enabled extension, fill the controls and press **Обновить**. Values go to the sandboxed section callback, not the public site. The initial call has no submitted values. Never enter credentials. See [Stamp](../extensions/stamp.json) for a filterable report.

## Multiple repositories

Set `TERRA_REPOSITORIES` to a JSON array, for example `[{"name":"core","url":"https://repo.example/index.json","key":"BASE64_PUBLIC_KEY"}]`. Unset `TERRA_REPOSITORY_URL` when using this form. Each feed requires an independently pinned key and the same expiry rules. A failed feed or a name claimed by two feeds blocks the entire catalog. Use only mutually trusted feeds: dependency resolution spans all of them. Combined limits: 64 packages and 8 MB.

## Coordinated upgrades

Check one newer version per enabled package, including any needed dependency upgrades, and choose **Проверить совместное обновление**. The first request stages changes then rolls them back after validating the complete enabled graph. Confirmation rechecks digests and the installed set, commits and **activates** the selected code together. Back up first. Unlike ordinary replacement this command does not leave packages disabled. Newly required packages must be installed and enabled separately.

## Resource permission matrix

Administrators open **Права ветки** and check forbidden actions. Denials apply to the page and descendants, intersect existing grants, and cannot be lifted below the branch. Edit denial also blocks creation and drafts. Publication includes schedule, URL and parent changes, not editing text on an already published document. Non-admin moves cannot change effective denials. Save the full site. The full manager may retain titles and tree structure of masked pages. Visitor access is a separate policy.

## Role-required MFA

Configure a backed-up `TERRA_MFA_KEY` first. Set `TERRA_MFA_ROLES=editor,secure` with exact manager role names, or `all` for every manager including root. Restart to apply. Invalid keys or empty entries prevent startup. Check spelling: unknown names apply only if that role is later used. A 202 login requires enrollment at `/account/mfa?manager`; manager APIs remain inaccessible. Confirmation revokes sessions. An emergency code also requires fresh enrollment. Required roles cannot disable protection. Secure initial passwords and supervise enrollment. This policy does not apply to visitors.

## Scheduled backups

Adapt `deploy/terra-backup.{service,timer}` for a single Linux installation with local flock support. Create a private 0700 destination outside all sources, owned by the service user. Populate the protected EnvironmentFile with the same storage settings as Terra; add `--postgres` and libpq variables where applicable. Install both units, reload systemd, enable and start the timer. `terra backup scheduled /var/backups/terra --hours 24 --confirm` creates one verified bundle per UTC epoch interval. Hourly retries verify an existing interval instead of overwriting it. Monitor failures, free space and off-host retention; no automatic deletion. An exclusive `storage/.backup.lock` blocks manager file and bound source writes (503); active file writes defer backup. DB writes continue using native snapshots. Do not mix with older binaries or external writers. S3 mirrors must be separately refreshed and frozen; no atomic remote snapshot.

## Restore rehearsal

For trusted SQLite bundles run `terra backup rehearse /private/site-01 --scratch /private/test --confirm` using a private scratch directory outside the backup. Allow room for the complete restore plus temporary database files. It checks transient tables, metadata, ordered IDs and latest non-tombstone page identities for every retained snapshot before and after REINDEX, ANALYZE and VACUUM. Sizes and commit count are printed. Only the scratch database changes; the rehearsal is removed. This is not a full application validation. For PostgreSQL use the isolated restore procedure and test the restored site.

## Large-site operational review

See [operational review](review-90.md) for reproduction, raw data, single-instance deployment gates and limits of the synthetic workload.

## Incremental document validation

The server compares the new snapshot against the validated base. Only document title/body edits with nonblank titles qualify. Other differences fall back to complete validation. Permissions, form locks, audit, revision checks and event hooks remain active. The save event payload is serialized only if an enabled guest subscribes.

## Atomic configuration patches

Administrator POST `/admin/v1/config` with `{"version":7,"changes":[{"key":"settings:phone","source":"123"},{"key":"chunks:Footer","source":"Contact"}]}` plus the normal session and CSRF header. Accepts 1–64 unique keys in 2 MiB. Settings can be created; templates, chunks, snippets and plugins must exist. No deletion or file-backed writes. The entire batch commits once or fails. Refresh on 409.

## Public page replicas

Start one normal writer first. Set `TERRA_PUBLIC_REPLICA=1` on additional processes using the same primary database, binary, element files and storage. Public nodes register anonymous page GET routes only, with no manager or job worker. Route accounts, submissions, assets, session-bearing traffic and administration to the writer. Avoid session cookies from anonymous nodes at the proxy. The page request checks the DB before cache lookup, loads and validates a changed revision, and returns 503 on refresh failure. Restart all nodes after restoring a database. This is a serving role, not a read-only SQL user; diagnostics may write. Do not mix releases or use lagging DB followers.

## Replica cache invalidation

The primary advances `cache_clock` in each package mutation transaction and on explicit or scheduled cache clears. Before serving the next page, a public node compares the epoch and site revision, reloads enabled guests and clears local page/fragment entries on epoch changes. A failed clock check or reload returns 503 rather than cached content. Already running requests can complete with the prior snapshot. Build Stamp before running `python3 tests/replica.py`.

## Background search indexing

Set `TERRA_SEARCH_WARM=1` per process for a single background builder. Notifications coalesce; immutable snapshots keep older results isolated. An early query may still build its own index. Allow extra CPU and memory for an in-flight snapshot. The admin dashboard API reports `search_index` as cold, ready or limit. Default remains lazy.

## Document model handlers

Set the optional model `handler` to the exact enabled package name exporting `resource`. Stamp demonstrates the contract in [extensions](extensions.md). The handler runs before Markdown sanitation and output formatting. Missing or disabled handlers cause a render error, including in preview. Remove the binding before disabling the package. Existing models default to no handler.

## Document event vetoes

Subscribe to `update`, `move_resource` and `schedule` as described in [extensions](extensions.md). Each receives an array of existing resource IDs. Hooks can overlap; rejecting one aborts the entire change. Sibling order alone and changes to computed descendant URLs are not direct moves. Stamp exports opt-in veto examples not subscribed by default.

## Extension editor suggestions

Choose **Подсказки расширений** on a document. The administrator explicitly shares the unsaved title and text with enabled `editor` guests. Results appear as plain text with per-item Apply buttons. Applying changes the buffer only. No package scripts, arbitrary controls or direct persistence.

## Group rollback

Check installed packages and use **Проверить совместный откат**. `rollback_group` accepts `names` of 1–16 active packages with previous manifests. No catalog is required. Review digests and versions; send the same names with the returned `approval` to swap all selected versions, validate the entire active graph and activate it. Previous means the last stored manifest, not necessarily an older version. Imported elements, settings and site data are not reverted.

## Offline release management

Use a dedicated operator-owned directory inaccessible for writes by the service user, e.g. `/opt/terra`. Obtain trusted binaries and SHA-256 pins independently. Run `terra upgrade stage /opt/terra ./terra-cms v1 --sha256 HASH --confirm` then `terra upgrade status /opt/terra --confirm`. Stop all nodes, take an offline backup and run `terra upgrade activate /opt/terra v1 --sha256 HASH --expect none --backup /private/site-01 --stopped --confirm`. Subsequent activations require the current label instead of `none`. Point your service at `/opt/terra/current serve` with the original working directory. Rehearse upgrades first. The flag is an operator assertion, not process detection. Inspect startup and HTTP health before reopening. To roll back, restore compatible data, files and configuration before switching to the old slot. `start.sh` remains a development command.

## Audit exports and retention

In the administrator journal use **Выгрузить JSON** to download up to 5,000 filtered events. Narrow broader queries; pages are fetched sequentially, not from a frozen snapshot. Secure exports separately. Set `TERRA_AUDIT_DAYS` to 1–36500 and schedule the `prune` job to delete up to 10,000 expired events per run. Pending operations are excluded. Deletion count is recorded in the same transaction. Invalid settings fail the job. Default is indefinite retention.

## Bucket object moves

Use **Переместить** for a single supported object up to 1 MB, same MIME type. Requires conditional multipart copy completion and multipart permissions, including abort. The writer serializes bucket mutations and checks source ETag/version and copied size before deleting. Use one exclusive writer and no external modifications. Copy and delete are not atomic. After interruption inspect both paths, pending audit events and unfinished multipart uploads. Existing links are not rewritten. Tested with temporary MinIO, not live AWS.

## Automatic named crop regeneration

Preset changes queue previously cropped images in the same transaction. The primary worker processes one image at a time, retaining prior bytes until each replacement commits. A newer preset, manual crop or removal supersedes earlier queued work. Three generation failures leave the image pending for manual intervention; see diagnostics and save its focal point again. This does not rebuild thumbnails or WebP files.

## Mixed workload benchmark

Use `tests/scale.py --seconds 120 --race` with an explicit optimized binary and count. The sustained phase checks the response body and version after each edit. See [measurements](load-104.md) for reproduction and limits.

## Workflow audit after stage 104

Run `python3 tests/replay.py` to compare repeated imports against an initial import followed by resource-level edits. The [workflow audit](review-105.md) distinguishes new Terra tests, pinned reference documentation and recorded live observations.

## Independent element history

Administrators can POST `history` with `key` and optional exclusive `before` to `/admin/v1/elements` for 25 rows, then `revision` with `key` and `version`. Writes and source versions commit together. Upgraded installations start with a baseline of current stored sources. Deleting a key or switching to a file ends its visible history. No automatic pruning; protect database backups as source archives.

## Source comparison and restoration

Open **История** in `/admin?elements`. Choose a revision to see the first differing line and read-only source. Select the destination range or insertion point in the editor and a range in the older source, then insert. Whole-text replacement requires confirmation. Saving uses the current editor version, never the historical revision number.

## File source archives

With administrator file editing enabled, **История файла** lists 25 pre-write copies at a time for the committed reference and path. Before replacement, Terra saves the prior source and pending audit row together. Failed attempts can also have copies. Restoring to the buffer does not write until confirmation and the usual version, syntax and digest checks. Archives survive audit expiry. Protect database access and backups accordingly.

## Post-commit extension events

Declare `after_commit` in an enabled package. Terra persists a delivery per subscribed manifest in the same SQL transaction as the site revision. A single background worker on the writer invokes the pinned guest only after publication of the snapshot. No page text or credentials in the event. Delivery outcomes appear in audit. Deduplicate using the delivery ID; a crash between execution and acknowledgment can cause replay.

## Delivery retries and recovery

The single writer polls pending deliveries, retrying after one and three seconds. Interrupted calls may be redelivered. Missing or changed recipients fail rather than accepting a new manifest. Administrators can review up to 100 failed/queued entries and retry or discard failed IDs via `/admin/deliveries`. Results are audited; successful rows are removed. Restore backups offline and review pending notifications before resuming the worker.

## Signed commit webhooks

On the writer set `TERRA_WEBHOOK_URL` to a trusted HTTPS receiver (literal HTTP 127.0.0.1 for tests only) and `TERRA_WEBHOOK_KEY` to a separate Base64-encoded random 32-byte key. No redirects or proxy; timeout eight seconds. Verify lowercase hex `X-Terra-Signature` as HMAC-SHA256 of `X-Terra-Time` (Unix seconds), a literal dot and raw JSON bytes. Compare in constant time, reject stale timestamps, deduplicate `id` and return 2xx. Each attempt signs a new timestamp. Pending messages are pinned to both URL and key. Never reuse production webhook configuration in restore rehearsals.

## Standalone extension pages

Use `/admin?sections#Stamp` or **Отдельная страница** in the sections panel. The dedicated administrator page renders enabled section names, report tables and typed query forms using the same API as the workspace. It does not retrieve the site snapshot or run package-supplied browser code.

## Extension state

An enabled section guest with `storage` gets a private string map as `state`. **Сохранить данные** invokes storage with validated form values and an optimistic token. The host checks the new map, renders the report and commits with an audit row. Refresh rejects stale saves. State is shared by administrators but isolated by name and manifest digest. A new manifest starts empty, reverting to the same digest reuses its map. Uninstall deletes all maps for the name. Never store secrets.

## Extension-validated TV controls

Create a `custom` TV with `options` such as `["text","Stamp"]`. Control choices: text, textarea, number, date. Stamp accepts empty values or SKU- prefixes. Values are capped at 16 KiB. New schemas validate the default and applicable explicit values; later saves check changed values and template switches. A missing validator blocks these edits, not startup. Up to 256 guest checks per commit. Preview is not proof of acceptance.

## Custom data response types

Administrators can set `suffix` (dot and 1–16 lowercase ASCII letters or digits) and `mime` together. Text permits text/plain, text/csv, text/calendar, text/markdown and text/tab-separated-values. Use application/json, application/xml, application/rss+xml, application/atom+xml or application/vnd.NAME+json or +xml with matching base formats. Template output must already encode the data. JSON validation, sandbox CSP and nosniff also apply on custom URLs. No content negotiation.

## Core editor field layout

Use the Up/Down buttons in Forms and save the complete site. The profile's optional `core` sequence contains unique keys from title, template, parent, slug, published and menu. Omitted controls follow in default order. Homepage omits address controls. Moving a field preserves original listeners, locks and the role/template/action matching rules.

## Role workspace builder

In **Рабочие пространства**, choose a role, add tools, reorder, apply the profile and save the full site. Shortcuts mirror the existing manager controls, not new grants. Tools unavailable to a user are omitted and server authorization still applies. An empty selection restores the default sidebar.

## Configuration transfer

Use **Перенос конфигурации** on the source, then review the JSON offline before importing on the destination. Only trust reviewed markup. `POST /admin/v1/transfer` accepts `export` or `merge` with `version`, `bundle` and optional confirmation `approval`. Format 1 merges templates, chunks, settings, setting_specs, variables, models, crop_presets and dictionaries by top-level key. A locale replaces its entire dictionary. No deletions of top-level keys, script import, file bindings, resource migration or role changes. Bound targets conflict. Review `+` and `~` entries before committing. Standard validation and hooks still apply. Verify extension names, asset references and public settings manually.

## Controlled schema migrations

After setup, stop all nodes and verify an offline backup. From the installation directory run the new binary with `schema plan`, `schema apply`, then `schema check`. These commands start no web server. The first ledger covers crop queue, package state, file archives and their lookup index. Existing tables are adopted with IF NOT EXISTS; verify the actual schema separately. New steps execute in a transaction with ordered SHA-256 checksums. Gaps, unknown future steps and modified checksums fail. `TERRA_SCHEMA_MODE=check` refuses pending ledger steps on writer startup; replicas always check. Default writer mode is `apply`. Legacy bootstrap still runs separately on startup. A create-enabled SQLite URL can create an empty file even for plan. Restore backups for rollback; no down migrations.

## Development and recovery rehearsal

Build with `cargo build --release --locked`, then run `python3 tests/operations.py`. See [the rehearsal](review-120.md) for what is checked, isolation requirements and limitations.

## Shared working copies

Open **Рабочая версия** on a published document. Its separate form starts from committed text, not unsaved workspace changes. POST /admin/editorial read, save and discard use page ID, a page fingerprint (base) for saves and a rotating draft token. All scoped editors share one copy. These are not private autosaves. A changed document blocks replacement until discard. Unpublished or trashed documents hide the copy; purge deletes it. Saving a draft does not advance the public revision.

## Editorial review

Use submit, return, approve and publish on /admin/editorial with the current token. The last text author cannot approve their own submission. Approval and publication require publication rights. Work under review is read-only until returned. Publication rechecks document identity, permissions and hooks, then deletes the draft in the same revision transaction. Direct edits bypass this process by default; TERRA_REQUIRED_REVIEW can restrict them for selected roles.

## Role-based review transitions

Set `TERRA_REVIEW_ROLES` to JSON such as `{"publish":["admin"],"discard":["admin"]}`. Keys save, submit, return, approve, publish and discard restrict the corresponding action on a working copy. Missing keys retain standard permissions; empty lists disable the action even for administrators. Restart after changes. Invalid action names stop startup. Review and approved states lock text; return unlocks it and clears the approval.

## Editorial assignments

Publishers can assign an existing manager with edit access by name or clear the assignment. Editors can append up to 100 plain-text notes of 2000 bytes each. The assign and note actions rotate the draft token without changing the last text author. These roles can be narrowed with TERRA_REVIEW_ROLES. Notes and assignments are removed with the working copy; they are not public comments.

## Publication calendar

Open **Календарь публикаций** in the full workspace. Calendar reads use saved publication flags and timestamp boundaries, in the browser’s local time zone. The calendar command accepts Unix seconds from (inclusive) and until (exclusive), up to 32 days. Results include editable resources only; actual visibility also depends on ancestors, domain and visitor rights.

## Scheduled editorial publication

Only root can schedule an approved working copy (due: Unix timestamp within 366 days) or cancel it. The writer checks for due work in the maintenance loop, including after downtime. Schedule freezes transitions. Published flag, deletion, page fingerprint, admin publish policy and normal commit validation are checked at execution. Blocked attempts remain for inspection and cancellation after the document is accessible again. Audit attributes execution to system.editorial. Isolate restored databases: overdue tasks can run at startup.

## Scheduled text rollback

In page history an administrator can use **Подготовить откат**. The rollback action takes a current page fingerprint and a historical resource revision, respecting ID lifetime boundaries. It explicitly shares the old title and body with the current editorial team. Check for sensitive text first. It cannot replace an existing working copy. A manual edit removes the origin marker. Submit for independent approval, then have the owner schedule it. Restoration writes a new revision and preserves visibility dates, URL, TVs and permissions.

## Batch TV updates

Choose **Изменить TV** in group actions. POST /admin/v1/pages with action tv, version, 1–256 unique ids, name and reset. Supply the stored string value only for reset=false. Reset removes the key, resuming inheritance or defaults. Expanded values are limited to 2 MB. Templates, rights, field locks and validation apply to the entire selection.

## Resource CSV exchange

Administrator tool **Обмен CSV** exports all or selected non-deleted documents from a clean workspace. Maximum 256 rows and 4 MB. Use the same site and revision. Preserve version,id,title,content header, unquoted numeric columns, double-quoted text with a literal leading apostrophe, doubled inner quotes, UTF-8 and comma delimiters. Use a text importer that preserves the prefix and disables formulas. Export may contain private content. Check each difference and apply to the unsaved workspace; Save all uses standard validation, rights and conflict checks.

## Batch image maintenance

Select 1–50 library images as administrator. **Описание alt** stores up to 512 bytes per image in one transaction. This default is used by the library Insert action, not retroactively applied to pages, gallery rows or other editors. **Обновить кадры** submits individual audited crop requests using the listed focus or center. Keep the dialog open; failures list unchanged files. Original uploads are not rewritten.

## Unused source candidates

Administrator **Неиспользуемые элементы** checks the workspace, including unpublished and trashed resources. Templates attached to pages, models and TVs, and block chunks are starting points. Literal chunk calls and common chunk arguments are followed recursively. Media IDs are searched separately in stored strings including field JSON. Bound elements are excluded from candidates. This is a review list, not proof: inspect scripts, external files, private drafts, old revisions, cached pages and off-site links before deleting anything.

## Dependency explorer

Administrator **Зависимости** searches keys such as chunks:Footer. Switch direction and follow a result. Breadth-first traversal shows shortest distances, identifies paths back to the selected node and displays up to 200 results at a time. Literal TV references, settings, resource IDs, snippets and package tags supplement the chunk and image inventory. Graph edges are references, not proof of execution.

## Internal link checks

In a clean administrator workspace run **Проверка ссылок**. The server computes current resource paths and anonymous availability. The browser checks root-relative Markdown links, quoted href values and literal resource ID tags in templates and chunks. Document links use their own domain; shared markup uses the primary domain. Check redirects and intentional restrictions manually. No outbound requests or external crawling.

## Pre-publication checks

**Перед публикацией** sends the proposed site to /admin/preflight for revision, form-independent site validation, binding and pre-commit guest checks. It lists up to 200 proposed audit items, plus static warnings about anonymous links, absent chunks and media. No revision, delivery, scheduled work or public state update is created. Diagnostics may record binding errors. Results are not a lock or approval: actual save checks again.

## Multi-editor rehearsal

See [editorial rehearsal](review-135.md) for standalone HTTP, Node and optional Firefox checks. Never reuse a test database between scripts.

## Working copy metadata

The working copy editor accepts fields and seo as complete JSON objects. Omitting either on save retains its current draft value or falls back to the live document. Replacing fields removes omitted local keys. Site validation and form locks apply. Manual and scheduled publication apply the same data. Legacy text-only copies and historical text rollback keep live metadata.

## Mandatory review

Set TERRA_REQUIRED_REVIEW=editor,contributor on the writer and restart. Listed non-admin roles cannot directly change published resources, their relative order, publication flags or site elements through site commits. Use shared working copies for published document edits. Initial publication, structural changes and other unsupported updates require another authorized role. Unpublished edits remain subject to ordinary permissions. Admin cannot be listed. Default is optional review.

## Sequential approvals

Set TERRA_REVIEW_ROUTE=editor,admin on the writer. Up to six role names, repeated roles require separate manager names. Each approver must have edit, publish and approve rights and cannot be the last author. Return resets all steps. A route change blocks existing approvals including scheduled ones until returned and submitted again. With no route, a single eligible reviewer suffices.

## Manager notification center

Open Уведомления. POST /admin/notices supports list and read with id; administrators may send to a manager name with recipient and message (up to 2000 bytes). At most 100 messages per recipient, ordered by second and ID. Revoking the account clears its inbox. Treat messages as administrative records, not a place for secrets.

## Workflow notifications

Author, current assignee and recorded approvers receive status notices, excluding the acting account. Root also receives submissions and blocked jobs. Returning a document clears its approvers. The message carries the event label and page ID, not text or note contents. Current edit scope is checked at listing time. Page purge removes the related notices.

## Compare stored page revisions

In page history select the first revision, navigate earlier or later batches, then choose the second. Both are loaded independently under the administrator history permission. The comparison includes all differing serialized attributes, including removed keys. Return to history to use field recovery separately.

## Line-level comparisons

Stored page pairs show changed body lines. In the lightweight source editor the comparison highlights changes from historical source to the current buffer. After editing, press Сравнить строки to recompute. Plain text, with old and new line numbers and explicit minus and plus markers. Falls back to raw comparisons above 1M characters, 1M comparison cells or 5000 changes.

## Document editing leases

Блокировка uses POST /admin/team with page and status, lock or unlock. A temporary writer-side account lease prevents other accounts changing persisted page data or advancing the draft. Administrators may release another account’s lease. Notes, cancelling jobs, changes to other pages and ordering alone are not locked. A conflicting scheduled publication is blocked for manual review. Up to 1024 active leases.

## Active document editors

A visible full editor sends present to /admin/team approximately every 25 seconds. Presence expires after 75 seconds and is visible only to authorized editors of that resource. At most 4096 page/account pairs and 50 other names per response. No body, cursor or draft text is shared. Status reads do not refresh presence or renew a lease.

## Drag-sort editor forms

Under Формы drag a row onto another within its own group. TV reordering renumbers all listed controls without changing tab assignments. Arrow buttons and numeric inputs remain alternatives. Apply the profile and save the workspace to persist it. Hidden, required and role rules still apply.

## Create documents from CSV

Administrator CSV creation uses key,parent,slug,template,title,content. Use unique positive numeric file-local keys, parent 0 for the selected destination, otherwise another file-local key. Four text columns follow the quoted apostrophe convention. Example: `1,0,"'news","'Base","'News","'Text"`. Up to 256 rows and 4 MB, including out-of-order children. Check the proposed site before staging in the editor and save all separately. No overwrite or automatic publication.

## Import tree preview

CSV creation runs site preflight with the proposed rows, then displays a parent-first tree. Expand each row to inspect the proposed body. Close without making changes or explicitly stage the set, opening the first root. Invalid parents, cycles, conflicting routes and unavailable templates prevent staging.

## Branch exports

Administrator tool Перенос веток sends export to /admin/v1/branches with version and roots. Select 1–32 disjoint branches, 256 resources and 8 MB total. Uses site order and includes unpublished content. Trash is skipped; domain roots, the homepage and visitor-restricted branches are not exportable. Protect exports like site backups. Templates, TV definitions, user accounts, access rules, discussions and media files are not included.

## Reviewed branch import

Administrator POST /admin/v1/branches import accepts version, parent and bundle. Inspect ids, pages and routes and repeat with approval. The normalized plan is bound to the target version; the normal commit validates again. Parent IDs, internal mirror and numeric redirect targets and resource TV values are remapped; outside references in these locations are rejected. Static resources are not supported. Publication, menu, schedules and translation associations are cleared. Check trusted source markup, embedded URLs, metadata, assets, templates, layouts, model settings and target permissions separately.

## Cross-installation editorial rehearsal

See [the two-site rehearsal](review-150.md) for reproduction and the operator checklist. Run python3 tests/promotion.py after building the debug executable.

## Drag-and-drop block ordering

Drag a block legend within its current list, including a column. The drop moves the source to the target position in the unsaved TV value. Arrow buttons remain available. Save the document separately.

## Inline block preview

Choose Блоки в макете in the top-level blocks field. The sandboxed frame uses the normal page preview endpoint, including custom sections and templates. Use refresh after edits. The template must actually render the field with Blocks.

## Nested block groups

Blocks support @section and @container with children encoded as a JSON list string. They render as section and div. Groups and columns share a maximum of two layout levels and 100 total rows per field. Existing custom section names remain valid.

## Section appearance

Groups accept optional padding small/medium/large, width article/wide, align left/center/right and a six-digit hexadecimal background. Omitted values leave theme defaults in effect. The renderer emits only server-approved properties.

## Responsive block visibility

The three checkboxes use viewport widths below 600px, from 600px to below 1000px, and 1000px or greater. Defaults show all. The optional value hide on phone, tablet or desktop generates a class with a media query. Themes need a suitable viewport meta tag and CSS support.

## Curated section sets

An administrator can check В набор within one list and choose Сохранить отмеченные. Save all to commit the library change. The selection follows list order, not click order, and resets when a structural edit redraws the list. Insert a copy to edit it independently.

## Linked global blocks

Choose Связать in a top-level block library to place an @shared reference by name. Replacing a named set in that field updates every linked placement after Save all. Заменить копией detaches it. The server validates expanded size, types and row count, rejects missing sets and nested links. Shared changes affect published output; limit library curation to trusted administrators.

## Visual page canvas

Use Править в макете for stored HTML templates with literal title, pagetitle or content tags in the body. The manager adds edit markers only to its preview copy. Scripts, form submission and external resources are disabled. Changed body markup becomes HTML. Apply stages local edits only; cancel discards them. Save and review permissions still apply.

## Template variables on the canvas

The visual canvas replaces simple literal TV tags with native controls using a separate page copy. It honors the template assignment and hidden fields. Apply transfers changed values only. Normal validation, policies and mandatory review still apply on save.

## Source highlighting

Open /admin?elements. The source remains a native textarea. The separate text-only layer marks HTML names, Terra tags, quoted strings, comments and common script keywords. Switch it off for plain editing. Beyond 200000 characters or 10000 lines the editor falls back to plain text without numbering.

## Tag completion

In /admin?elements type a prefix such as [[$Fo and press Ctrl+Space. The server returns up to 32 matching names. Stored source permissions filter chunk, setting and snippet suggestions. The button completes the token at the original cursor position without saving.

## Source search and replacement

Administrator tool Поиск и замена works on a clean full workspace. Searches templates, chunks, snippets and plugins with case-sensitive literal matching. Bound files are excluded. Review each difference, check the desired elements and transfer the changes to the editor. Preflight runs before staging; Save all commits them. Up to 64 matching elements, two million result characters.

## Workspace tabs

The full editor groups up to 16 open targets into pages and administrator elements. Closing an inactive shortcut does not undo its edits. Save all still includes every buffered edit, including closed tabs. Deleted and inaccessible targets are omitted.

## Personal workspaces

Choose Запомнить in a clean full editor and Мои вкладки to recall saved targets alongside the active one. POST /admin/desk accepts read or save with up to 16 tab/key pairs. Only references are stored, not unsaved content. Access is checked on write and recall. Account revocation and resource purge clear related entries.

## Pottery studio showcase

See [the studio guide](studio.md) for a disposable launch and a browser rebuild of the homepage. Manager scripts are embedded from resources/js/manager, visitor scripts from resources/js/public. Rebuild the executable after any change. Run python3 tests/layout.py to verify the README language split and root layout.

## Typed field values

TVs store strings. Use `1`/`0` for checkboxes (required means checked), `YYYY-MM-DD` for dates, `HH:MM` for times and `#RRGGBB` for colors. Separate multiple choices with `|`. Radio and multiselect options must be distinct and nonempty. Resource values store a positive page ID and render the visible URL or an empty string. Image fields use public `/media/{id}` URLs.

Repeater TVs store JSON arrays of objects with string values. Limits: 100 rows, 16 columns and 256,000 bytes per value. Column definitions use `name:type`, defaulting to text. Allowed types: text, textarea, number, checkbox, date, time, color and image. Remove obsolete values before removing a column.

## Element organization

Categories have globally unique names, a maximum depth of 16 and one optional parent. Existing flat assignments stay at the root until moved. Only empty leaves can be deleted in the manager.

The nearest explicit category rule for a manager role overrides its ancestors. Default source access remains read-only. Denied source values are blanked in manager responses and restored server-side on save and preview. Names, category metadata and rendered output remain visible; this is not secret storage. Edit mode requires the edit grant and permits changing existing templates and chunks only, including markup used outside a resource group. Treat it as site-wide publishing authority.

## Moderated visitor registration

Registration is closed by default. [Automatic admission](community.md) is a separate opt-in alternative to moderation. The switch and pending applications are independent of site history. Only administrators can approve, reject or assign memberships. Approval grants access to all signed-in-only sections even with no groups. Names are self-asserted; verify applicants through a separate trusted channel. Registration itself does not verify the applicant’s identity; a signed-in visitor can separately verify a recovery address when mail is configured. The global intake interval is five seconds and the queue holds 100 applications. Review pending entries manually; configure upstream request limits and abuse protection before opening registration publicly.

## Tree placement

The manager uses one version-checked placement operation for a drag. It requires a clean workspace and permission to edit and publish within scope. The server checks source, destination, visitor boundaries, tree structure and forms before committing. For keyboard access use the parent selector and order arrows, then Save all.

## Recovery copies

After 1.2 seconds without edits, the manager sends the current page title, body and fields to private storage. Not covered: new pages before first save, tree operations, element changes, permissions and publishing settings. Copies are scoped to the current manager credential and current page access. Changing the password loses access to old copies. Limit: 50 copies per credential, 1 MB per copy. They expire after seven days; expired rows are pruned on the next successful autosave. Purging a page removes its copies. Copies from other tabs remain until deleted or expired. No publication or revision is created by autosave.

## Recovery email

Disabled unless `TERRA_SMTP_HOST` is set. Configure `TERRA_SMTP_FROM` and, for authenticated submission, `TERRA_SMTP_USER` and `TERRA_SMTP_PASSWORD` in the private environment. Remote relays require STARTTLS (port 587 by default); only the literal loopback host `127.0.0.1` accepts plaintext SMTP for local testing. Override the port with `TERRA_SMTP_PORT`. Do not send passwords in mail.

Signed-in staff (except root) and visitors can bind an email at `/account/recovery` using their current password and an emailed confirmation code. Reset requires the account type, name, exact verified email and a fresh code. Codes expire in 15 minutes. Only code digests are stored; verified addresses are personal data in the database. Mail is sent in-process and not retried on shutdown. Check diagnostics after delivery failures. Limits apply per active code and to recipient and global sending rates. Also rate-limit the route at the proxy. The HTTP tests use a private loopback SMTP sink.

## Credential rotation

Staff and visitors confirm their current password to generate a replacement. For lost credentials verify the identity out of band before using the administrator reset and transfer the generated password securely. An administrative reset removes the verified address. Re-enroll after signing in. The replacement and session revocation commit together; roles and memberships are unchanged. Only the response contains the new plaintext credential. Owner rotation is offline only.

## Session management

Upgrading signs out older sessions. Each manager and visitor login has its own revocable record with a 12-hour absolute lifetime. Framework or browser sessions may end sooner; closing the browser without signing out may leave an inactive record until expiry. Activity timestamps update at most once per minute. Expired records are pruned on login. Administrators may disconnect any other login; use logout for the current manager session. Revocation applies on the next request, not to in-flight responses.

## Admin audit journal

The administrator-only journal starts at upgrade time and is not part of snapshot exports. It records successful manager login/logout, resource changes and ordering, changed setting and element names, access rules, account and group management, packages, media, file operations and cache resets. It does not record page bodies, field values, passwords, package binaries or file contents. Names and paths are visible to administrators. Dates are stored as Unix seconds and displayed in the browser's local time.

Database mutations and their audit records commit together. Local filesystem writes first create a pending record, then mark it done or failed. Check pending entries against the filesystem after interruptions. This is an application activity journal, not a tamper-proof compliance log. It does not record ordinary reads or rejected login attempts. There is no automatic expiration by default. Plan storage, backup and retention accordingly.

## Security and backups

- Do not expose the development server directly. For evaluation keep it on loopback. Before deployment review TLS, trusted Host routing, request limits, login throttling, backups, logs and permissions. Do not serve the project directory.
- Configure DNS and proxy routing separately. Set bare lower-case domains without port or scheme. The Host header selects a domain root, not an access boundary. Unmapped hosts use the default tree unless the home page has an explicit domain. Restrict allowed hosts upstream.
- Rotate the owner's key with the server stopped: `openssl rand -hex 24 > storage/admin.key`. A restart clears in-memory sessions. New users receive a generated key displayed once; revoking their account prevents use on later requests.
- Built-in editor and viewer roles can read drafts. Custom roles see tree metadata, site elements and media; page bodies and fields outside their group are masked unless granted read_all. Policies are for manager editing, not private public-facing pages. Do not put credentials in the site snapshot.
- Policy grants: edit is required to save, create adds pages, publish controls publication state, schedule, moves, slug and language, trash controls soft deletion and restoration, upload controls library uploads. By default, directly editing a published page changes the live text on save. [Working copies](#shared-working-copies) support approval, and [mandatory review](#mandatory-review) can block direct changes for selected roles. Only administrators change domains, permanently delete pages, create or delete elements, manage packages and modify the default local file tree.
- Trust administrators and imported code. Audit scripts and templates before enabling them. Restoring a snapshot also restores policies and element code. Deleting and recreating a policy under the same name can restore grants to existing accounts.
- Back up the database, private configuration, owner key, public files and external storage. Stop the process before copying a local database; use a consistent backup for a remote database. Protect snapshots and backups like private site data.
- There is no fixed page count or snapshot-size cap in storage. The full workspace still loads the entire working site and whole-site saves and previews must fit a 16 MiB request. Use the lightweight tree or element editor for individual edits. The import converter checks the same limit. A package subscribed to the save event still has its 4 MB input budget. Tree depth is 32, site history retains 50 commits, and page cache capacity is 32 MB. The single writer coordinates snapshots and cache invalidation with anonymous public nodes. Multiple writers are unsupported.

## Verification

```sh
cargo test --locked
cargo clippy --all-targets -- -D warnings
python3 tests/smoke.py
```

The HTTP smoke test requires Python 3 and requests. By default it uses a temporary site. Set `TERRA_TEST_DATABASE_URL` **only** to a disposable empty test database: the test writes there and does not clean it up. For extension coverage build the [sample](extensions.md), then run `TERRA_TEST_WASM=1 python3 tests/smoke.py`.
