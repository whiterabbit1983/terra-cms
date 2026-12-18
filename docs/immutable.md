# Immutable runtime · Linux, Windows and macOS preview

[Русский](immutable.ru.md)

```sh
terra new company --starter business
terra dev --directory company --editor
# Ctrl+C
terra release keygen --key company.key
terra build --directory company --site company --sequence 1 --key company.key --output app
# PIN = verify_key
terra release verify --app app --site company --verify-key "$PIN"
TERRA_VERIFY_KEY="$PIN" TERRA_SITE_ID=company TERRA_PORT=8081 ./app
```

Use the packaged Linux developer binary or build all Cargo binaries together. The packaged Linux tool embeds both precompiled runtimes. Keep the signing key **outside** the project and production; set PIN from keygen through a trusted channel, not from the artifact. Build only on a trusted host from reviewed sources. A signature authenticates everything the builder includes, not its safety.

## Development

Try `terra new store --starter shop` for a stocked shop at `/shop`, `--starter portal` for a news feed with a private field, or `--starter members` for an invitation-only photo club with a gallery, comments and private files. These examples include editable policies, not production data. Development previews the catalog and labels Operator-only sections. To try real actions use `build --profile operator` with a separate test database. A classic seed cannot carry the runtime policies and refuses export instead of dropping them.

Optional `--agent codex,claude` on new. Format 2 is file-authoritative. Commit terra.yaml, site.json, pages/**/*.md, templates, chunks, locales, components and assets. Keep unique numeric page IDs in JSON front matter; parent and slug define URLs, not filenames. A component folder contains component.json with a matching name, template.html and optional style.css and script.js. The opt-in source editor prints a separate private address; protect terminal logs. Create a draft by name, lowercase slug and parent ID. The editor assigns a stable ID, inherits the parent template and leaves the page unpublished. Edit title, slug and content in the structured view or switch to raw source for metadata. Existing inventory.json and accounts.json are editable too. Saving validates the project and records previous contents in .terra/history. History shows up to 50 entries for the file; selecting a revision only loads it for review. Saving again restores that content subject to the same conflict checks. Reload before saving after external edits. Visual blocks let you edit paragraphs, headings, quotes and list items, change their order by dragging or using the arrows, and duplicate or remove them. Blocks are separated by a blank line. Use Markdown source for complex formatting, fenced code and long documents. Preview renders the unsaved candidate after validation and displays sanitized HTML inside a sandbox; scripts and external styling are intentionally absent. The hash check is optimistic, not an OS lock against a simultaneous external write. Use Git for recovery. The legacy manager is still a separate mutable installation.

The editor checks the open file against the watcher's last scanned source hashes about once per second. It warns about an external change without replacing your draft. This is not shared keystroke editing. If scanning fails, use the terminal diagnostics; Save always rechecks the file independently.

To review another branch, open a separate trusted format 2 checkout (for example via Git worktree) and start `terra dev --directory company --editor --reference ../review`. **Compare checkout** shows saved source changes from the working project to the reference, not binary assets, Git history or unsaved text. The reference is read-only to this interface. The browser cannot supply another directory. No Git client is required by Terra, and no branch is switched or merged.

**Compare & merge** compares the version you opened, your unsaved edits and the file on disk. Independent edits to title, slug and body combine in memory. The structured editor also combines two disjoint body edits separated by a unique unchanged line (up to 150,000 characters per version). Review the combined text; line separation does not imply semantic independence. Other conflicts require an explicit choice. In source mode the entire file is one field. Cancel preserves your draft. Review and save separately; the server checks the new base hash and validates the project again. If a page moved, the comparison locates its unique ID and shows the new destination before merging. Cancel keeps the old draft and path. Deleted pages, changed or duplicate IDs cannot be merged. File history remains keyed by path.

**New component** creates a folder with component.json and template.html. The card designer edits a heading and plain text, escaping HTML and tag syntax. Creation writes the initial files; subsequent edits require Save. Open a shared template with one `[[*content]]` slot and choose Design to insert, drag, reorder or remove component references immediately beside it. Preview the unsaved layout on a page using that template by ID. Saving changes all pages using the template. Custom markup stays in the source editor, not in the visual card designer.

For a responsive layout choose Row and wrap the page body. Add a component inside the row, then wrap each sibling in a Column. Stack arranges children vertically. Indent moves an item into its preceding container; Outdent moves it after its parent. Unwrap keeps all children. The designer limits the tree to eight levels and 300 items. The generated area is delimited by terra-layout HTML comments. Unknown markup inside those markers requires source mode; the designer leaves the surrounding template untouched.

**New form** creates a disabled webforms/NAME.json with one email field and the trim handler. Use Design to edit labels, the success message, required flags and field types, add or reorder up to 16 fields and enter select options one per line. Apply form updates the editor buffer only. Review the JSON and save before placing the displayed Form tag in a template. Enabled forms require Operator. Use raw source for advanced handlers or conditional fields; editing them does not make them supported by the immutable compiler.

**Models** opens runtime.json, creating an empty object only if missing. New models start with a required title and no public fields. Add typed fields, require values, set choices one per line and arrange the public projection separately. Make public requires confirmation because it can disclose previously stored data. Hide removes a projection entry, not data. Apply models only prepares JSON for review; save explicitly, then build Operator and inspect the release plan. This does not edit production records or migrate data.

**Translations** opens or creates a language dictionary such as locales/en-gb.json. Choose a second dictionary as a read-only reference. Missing keys remain absent until edited, so fallback still works; an explicit empty string is different. Remove translation restores fallback for that key. Apply and save affect only the selected dictionary, not the reference or any running installation.

### macOS (experimental)

Use a matching thin arm64 or x86_64 builder. To preserve the Mach-O executable's existing signature, build a directory ending in .app instead of appending bytes to the executable. Launch the server from the terminal, not Finder.

```sh
terra build --directory company --site company --sequence 1 --key company.key --output company.app
terra release verify --app company.app --site company --verify-key "$PIN"
TERRA_VERIFY_KEY="$PIN" TERRA_SITE_ID=company TERRA_PORT=8081 ./company.app/Contents/MacOS/terra
```

Transfer the entire bundle unchanged. The fixed Info.plist and directory layout are checked; the reported SHA-256 covers Contents/MacOS/terra followed by Contents/Resources/site.terra. The latter contains the signed compiled payload, not a development checkout. Extra entries (including .DS_Store), links inside the bundle and existing destinations are rejected. Give a separate service user read/execute access only, and keep state outside. This is not Developer ID signing, notarization, a launchd installer or Linux slot deployment.

### Windows PE preview

Local Strict example in PowerShell, in a new private directory. Stop on any error. Never transfer company.key to a server.

```powershell
.\terra.exe new company --starter business
$keys = .\terra.exe release keygen --key company.key --json | ConvertFrom-Json
$env:TERRA_VERIFY_KEY = $keys.data.verify_key
$env:TERRA_SITE_ID = "company"
$env:TERRA_PORT = "8081"
.\terra.exe build --directory company --site company --sequence 1 --key company.key --output app.exe
.\terra.exe release verify --app app.exe --site company --verify-key $env:TERRA_VERIFY_KEY
if ($LASTEXITCODE -eq 0) { .\app.exe }
```

The Windows builder targets a matching 64-bit Windows host. Use a private working directory with restricted NTFS permissions for the project, signing key and output. Run the same build command with `--output app.exe`. The PE32+ loader checks reject DLLs, wrong machine types, truncated sections and an existing certificate table. Verification reports `windows-pe` or `linux-elf`. Terra signatures do not replace Authenticode. Do not edit or sign the resulting executable again. Only use binaries obtained through a trusted channel.

Use a separate non-administrator account per application, read-only application ACLs, private writable state and a loopback port behind HTTPS. Do not share the deployment user or signing key. The Linux systemd, socket, AppArmor and slot commands do not configure Windows. The Windows CI check exercises standalone builds, tamper rejection and serving both profiles, not service installation or Windows host isolation. macOS remains a development tool target only.

Windows service mode is reserved for the Service Control Manager. Set TERRA_WINDOWS_SERVICE=1 only in the per-service environment for Terra-SITE. A direct launch with this variable must fail rather than start as a console server. Running is reported after binding the loopback socket. Stop and shutdown drain requests for up to 20 seconds.

### Native service registration (experimental, macOS and Windows)

Use a trusted administrator account on a disposable host first. Choose a unique lowercase alphanumeric site ID (1–20 characters) and loopback port (1024–65535). Stage the **verified** application at the fixed path below. The first command only plans; replace PIN and HASH with the independent trust pin and approved application digest. For Operator use `--profile operator --owner-sha256 DIGEST` throughout; use the **sha256** from release credential, never the token itself. This initial service profile targets local SQLite, not provider integrations.

```text
terra release service --site company --profile strict --port 8081 --verify-key PIN
terra release service --site company --profile strict --port 8081 --verify-key PIN --action install --sha256 HASH --confirm
terra release service --site company --profile strict --port 8081 --verify-key PIN --action remove --sha256 HASH --confirm
```

- macOS: provision a separate non-login user _terra_company. Use /Library/Terra/company/site.app with root-owned directories and files. Only grant the service traversal, read and executable access. The installer refuses group/other writes and requires the Operator sibling state directory owned by the service user, mode 0700. Install creates a new org.terra.site.company launch daemon and bootstraps it. Removal checks the exact plist before bootout.
- Windows: stage C:\ProgramData\Terra\terra-company\app.exe in an administrator-protected hierarchy **before** installation. For Operator create the sibling state directory. Review NTFS ACLs separately: this command checks reparse points, not effective permissions. Installation registers Terra-company on demand as NT SERVICE\Terra-company and sets per-service environment values. Grant that identity read/execute only for the application, modify only for its own state; exclude other site identities. Then use `sc.exe start Terra-company`. Stop and wait for STOPPED before removal.

Neither installation creates users, manages firewall rules nor grants ACLs. Check the actual service identity, readiness digest, private state and restart on target. Removal requires the original application and matching options; it never deletes the site files or data. No automatic update or rollback is implied.

### Optional site-specific compilation (Linux)

The normal standalone builder requires no toolchain. On a trusted build machine only, add `--native --runtime-source /trusted/terra-cms` to the same build command. Use a matching reviewed Terra checkout **outside** the project with Rust, Cargo and dependencies already cached. Cargo runs offline with the lockfile. Never select a checkout or build environment supplied by an untrusted project. Isolate the build cache per trust domain: intermediate files can contain public site content.

This mode compiles the chosen Strict or Operator binary with a site-specific byte array using Rust include_bytes!. The signed manifest binds the executable hash and the ordered asset lengths and location. The server serves slices directly from the compiled array without decoding base64. Neither source code nor Cargo is needed to run it. Native Operator also compiles record validators from a fixed set of predicates for each model and field. Only validated identifiers enter generated string literals. Choice values and public projections remain signed data, never source code. Startup compares the entire signed model contract to its compiled digest before accepting records; a fresh signature alone cannot change that contract. The ordinary bundled Operator uses the generic validator. Check `native: true` in release verify.

## Production

Only rendered public static documents and selected assets are included. No manager, project, signing key or site database is needed for Strict. Drafts are not routes. Review generated content for private data. Scheduled pages, mounted sources, forms with server-only handlers, nonstatic output and unsupported resource types are not a supported migration path. Check links and CSP: inline scripts are blocked. Assets and scripts are public. The optional native Linux build specializes resources and model validation, not arbitrary business logic. It does not optimize images.

For a separate inbox add `--profile operator` to build and deployment commands. Provide TERRA_STATE_URL (dedicated SQLite file or PostgreSQL database) and TERRA_OFFICE_TOKEN (random 32 bytes as lowercase hex). POST JSON with contact and message to /api/contact. Protect /office behind a private gateway; its single shared credential can list the latest 100 entries and close or reopen them. Accounts and orders are separate opt-in features below. Member storage is a separate opt-in feature. Limit traffic, storage and retention separately.

For individual credentials replace TERRA_OFFICE_TOKEN with TERRA_OFFICE_USERS. Generate a separate secret outside the project using `terra release credential --output alice.key`. Deliver the file securely to its user; configure the service with only the printed SHA-256. Example variable value: `[{"name":"alice","role":"reader","sha256":"…","expires":1893456000}]`. Expiry is optional Unix time in seconds. A reader can view submissions, an agent can also change status, an auditor can only read /office/audit without contact or message data, and an owner has all permissions. Actor attribution is transactional with the status change. Remove the entry and restart the service to revoke access. Never share keys across sites.

### Static HTTP delivery

After signature verification both profiles prepare gzip alternatives for eligible public text, JSON and SVG resources of 1 KiB to 4 MiB. Only savings over 10% are retained, with a 16 MiB total compressed-body budget per process. No file cache is written. Identity and gzip have separate SHA-256 ETags. Clients can revalidate unchanged resources with If-None-Match (304). Preserve Vary: Accept-Encoding through the proxy. This optimization does not apply to dynamic API responses, accounts or uploaded files.

### Signed forms

In a local project create `webforms/lead.json`:

```json
{"title":"Contact","message":"Received","enabled":true,"handlers":["trim"],"fields":[{"key":"mail","kind":"email","label":"Email","required":true}]}
```

Add ``[[Form? &name=`lead`]]`` to a template and build with the operator profile. The signed schema determines allowed keys, types, lengths, required fields and choices. The public endpoint accepts anonymous URL-encoded POSTs at /api/forms/lead. A stale schema returns 409. Entries appear as form:lead with plain JSON values in the inbox. Use explicit handlers [] or ["trim"]; asynchronous forms, attachments, conditional fields, mail, retention and other handlers are not supported. The fingerprint is public, not a credential or anti-spam control. Apply proxy limits.

### Inventory and orders

Put `inventory.json` in the project root and build Operator:

```json
{"currency":"RUB","items":[{"sku":"tea","title":"Tea","price_minor":1200,"initial_stock":4}]}
```

Open /shop in Development for a read-only preview. Operator includes the storefront, quantity selection and order submission at the same path. Reserve /shop and /assets/terra-shop.js for it. In /office choose Orders, Inventory or Audit and press Load. The cart is local to the page. A retry in the same page reuses the request key if the data did not change; after a lost response check the inbox of orders before resubmitting from a new page.

Prices are integer hundredths (RUB, USD, EUR, GBP or CNY). Use permanent unique SKUs; never reuse one for another product. initial_stock only seeds **new** SKUs. GET /api/catalog returns a version and public prices, not quantities. POST /api/orders with JSON `{"version":"…","request_key":"32 lowercase random hex digits","contact":"…","items":{"tea":2}}`. Reuse the key for an identical retry against the same catalog. Changed payloads or old catalog versions return 409. This is a pending request, not a payment or reservation. Protect public endpoints with rate limits.

Readers can GET /office/orders and /office/stock. Agents or owners POST `{"status":"accepted"}` or `{"status":"rejected"}` to /office/orders/{id}. Acceptance deducts every line atomically or returns 409. Old quotes retain the original prices. Only owners may POST `{"version":1,"quantity":5}` to /office/stock/{sku}. Use current versions, not blind retries. The inbox and order views each show at most 100 records.

### Order history and cancellation

Office → Orders → History or `GET /office/orders/{id}` shows status, time and decision actor without contact details. Owners may cancel an accepted, **unfulfilled** order before any checkout claim via Cancel and restock or `POST /office/orders/{id}` with `{"status":"cancelled","confirm_order":"<same id>"}`. Confirm that goods have not shipped; Terra cannot determine physical fulfillment. All quantities return in one transaction with the audit record. Duplicate requests, missing products, exceeding the stock limit or any checkout attempt recorded in the database block cancellation (409). A cancellation is not a payment refund. Rejected and cancelled orders are final. Migration 10 requires an offline upgrade from earlier ledgers.

### Invitation-only member accounts

In /office load Inbox as an owner, click Invite member and share the invitation privately. Open /account to register, save the one-time display of the permanent key and sign in. Submit an order in /shop on the same origin; /account then shows its status and original quote.

Opt in with `accounts.json` containing `{"registration":"invite"}` in the project root. Operator only. Use HTTPS on a dedicated origin. An owner can POST /office/invitations for a one-use 24-hour invitation. POST JSON {display, invitation} to /api/member/register; save the returned random key privately, as it cannot be retrieved again. POST {key} to /api/member/login to receive a Secure, HttpOnly, SameSite=Strict cookie for one hour. GET /api/member returns only this member's profile and their latest 100 orders. POST {} to /api/member/logout to invalidate the session. In /account the current key plus a valid session authorize ending every session (`POST /api/member/logout-all`) or replacing the key (`POST /api/member/rotate`), both with JSON `{key}`. Both invalidate pending codes. Store the new key immediately: the response is the only copy. No matching by contact text. Anonymous orders stay anonymous. Optional mail: add `"mail":true` in runtime.json and configure TERRA_SMTP_HOST, TERRA_SMTP_FROM and optionally TERRA_SMTP_PORT, TERRA_SMTP_USER and TERRA_SMTP_PASSWORD in the service. Remote SMTP requires STARTTLS; 127.0.0.1 is for an isolated test sink only. The socket-only service template deliberately blocks TCP; provision restricted egress to a trusted relay before enabling. In /account verify an address with the current key and the emailed code. Only bound addresses can recover. Codes are single-use, valid 15 minutes. A successful reset replaces the key and revokes sessions. Requests return 202 even for unknown addresses; delivery is best-effort, not a durable queue. Native snapshots on both databases omit sessions, invitations and one-time mail proofs.

### Moderation and private files

With accounts enabled add `[[Comments]]` to an HTML template. Only compiled public pages using the tag accept comments. Never recycle their IDs. Submissions require login; readers see only published comments. Agent or owner chooses Comments in /office to publish or hide a message. The API checks the revision and logs the actor. The view is capped at 100 entries. Comment text is never evaluated as HTML or template code.

Add `{"uploads":true}` to runtime.json to enable /account private storage. Up to 32 files and 2 MiB per member, 256 KiB per file, ASCII filenames. Files are opaque database records, not paths. Downloads force attachment, application/octet-stream and sandboxing. There is no malware scan; treat downloads as untrusted. Set an overall database quota and align proxy limits. Removing either feature stops its endpoints, not its stored data.

### Business records

Define models in runtime.json (merge with uploads if needed):

```json
{"models":{"events":{"fields":{"title":{"kind":"text","required":true},"seats":{"kind":"integer"},"internal":{"kind":"text"}},"view":[{"field":"title","tag":"h3"},{"field":"seats","tag":"p"}]}}}
```

Choose Records in /office. A reader can inspect records; agents and owners can create, publish, update and archive them. Use ``[[Records? &model=`events`]]`` in a template. The build fixes the public columns and tags. Only published values from view are sent to /api/records/events; internal stays private. Empty view means no public feed. Never add private fields to view without reviewing existing content. Types: text, integer, boolean and choice with options. Up to 32 models with 32 fields each; feeds list the latest 100. Lists are rendered with JavaScript and textContent, not server-side HTML. There is no arbitrary script, SQL or relation language. Incompatible active records block a new startup.

### Member administration

With accounts enabled the owner can list members, suspend or re-enable access, and revoke all sessions. GET /office/members returns up to 100 members, session counts and versions, not addresses or credentials. Pass x-terra-after as the next after query parameter. POST /office/members/{id} with version and action (suspend, enable or revoke). The change, invalidation of sessions and pending codes, and audit entry are atomic. GET /office/members/{id}/events is available to owners and auditors. Suspension prevents new logins and suppresses public comments and gallery images without deleting orders. Re-enabling restores previously approved visibility and allows the original key, but never revives old sessions. Revoking sessions alone is not a remedy for a stolen permanent key. Migration 9 requires an offline upgrade from earlier chains.

### Moderated public gallery

Enable invited accounts and `"gallery":true` in runtime.json, then place `[[Gallery]]` on a public page. This is separate from private uploads. In /account members explicitly submit still PNGs for publication. Up to eight images per member, 512 × 512 pixels and 256 KiB per image before and after processing. Operator decodes the pixels and writes a new PNG without the original filename, metadata or trailing bytes. Animated images, SVG and other formats are refused. Metadata removal cannot hide information visible in the pixels.

An agent or owner previews the pending image under Office → Gallery before publishing or hiding it. Decisions use a revision and record the actor. GET /api/gallery lists the latest 100 published IDs; /api/gallery/{id} returns only published images. A member can withdraw their own submission, including a published one. Hiding or withdrawing prevents new downloads but cannot erase copies already obtained. Limit requests at the proxy, monitor disk usage and define your review and retention policy. Migration 6 requires offline activation from a previous schema.

### Hosted payment preview

Set `"stripe":true` in runtime.json with invited accounts and inventory. Provide TERRA_STRIPE_KEY, TERRA_STRIPE_WEBHOOK_SECRET and TERRA_CHECKOUT_ORIGIN (canonical HTTPS origin without trailing slash) outside the project. Each site needs separate credentials. Allow restricted HTTPS egress to api.stripe.com; the default network-isolated service does not allow this. Register /api/payments/stripe for checkout.session.completed and checkout.session.async_payment_succeeded. Preserve the request body and Stripe-Signature, use accurate time and separate proxy quotas for webhook traffic.

Only a signed-in buyer can start payment on an accepted order. The server uses the saved quote, never client totals. Settlement requires a signed event or authenticated provider lookup matching mode, site, session, order, amount and currency; returning to /account is not proof of payment. No card data is collected. Sessions older than 23 hours need reconciliation instead of automatic recreation. If a paid webhook is lost, the owner can select Check payment in Office or POST {} to /office/payments/{id}/reconcile. Operator fetches the stored session directly from Stripe, never trusts the browser to declare payment, and records the successful lookup with the actor. A pending or mismatched response does not mark the order paid. The lookup checks the linked PaymentIntent and captured charge, including amount, currency and live/test mode. Office shows the provider-reported refunded amount and dispute flag; the buyer sees the refunded amount. Changes are audited, including scheduled checks. The original paid flag records settlement, not net revenue. A dispute flag is not an adjudication. This does not submit refunds, handle dispute evidence, compute taxes or put items back in stock.

Optional TERRA_RECONCILE_SECONDS=900 (300–86400) starts a bounded reconciliation pass at startup and after each interval. At most 20 sessions per pass, least recently attempted first: paid orders and unpaid sessions up to seven days old. Use one scheduler per database. Older unpaid orders require a manual check. Failures do not erase the last observation. This requires provider egress and migration 7. Tested with a local protocol double only; verify in the provider sandbox before real use. After restoring state reconcile provider events before reopening checkout.

Order history in Office accepts a status filter and exact order ID. GET /office/orders returns up to 100 newest matches. Pass the response header x-terra-before as the next before parameter with unchanged filters. Ordering uses creation time and ID; this is not a frozen snapshot during concurrent decisions.

### Dispute review (migration 11)

After a paid charge is reconciled, an owner can choose **Check disputes** in Office → Orders. POST an empty JSON object to `/office/payments/{id}/disputes`. Terra asks Stripe for the recorded charge only. It rejects incomplete pagination, duplicate IDs, wrong mode, mismatched charge or currency, out-of-range amounts and malformed evidence summaries. A successful review adds a dated, attributed record. Owners and auditors may GET the same route for the last 50 reviews. The timeline shows the provider status, reason, amount, evidence presence, submission count and UTC deadline when available. It does not collect documents or customer details, submit evidence, decide the dispute, or change payment status. Submit and confirm evidence with the provider. Only a local protocol fixture has been tested.

### Full refund requests (off by default)

Migration 8. Both `"refunds":true` in the signed runtime.json and TERRA_ALLOW_REFUNDS=full in the service are required, in addition to Stripe checkout. **Enabling this with live credentials allows actual money movement.** Keep it disabled until the integration has passed provider sandbox and operational review. The owner sees Full refund in Office and must type the order ID. POST /office/payments/{id}/refund accepts confirm_order, amount_minor and currency. The server verifies the stored paid quote, fetches the provider charge again and refuses disputes, partial or completed refunds and repeat requests.

A unique claim containing the operator is committed before the provider call. The provider receives a stable per-order idempotency key. A 202 response acknowledges processing, not a successful bank transfer. The initial result may be pending, failed or require action; check the provider and reconcile the charge separately. A timeout, mismatch or crash leaves an unconfirmed claim and blocks retries. Do not delete it to force another request. A database restore may predate the claim: leave refunds disabled until all outstanding requests have been reconciled. No automatic inventory changes.

## Pull from a release server

On the target use `--app https://artifacts.example.org/company/42/app` with release verify, plan, activate or rollout. Optional `--ca /etc/terra/artifacts-ca.pem` adds a trust anchor, not a certificate pin. Supply the site key independently. Application downloads again and compares the reviewed SHA-256. No redirects, HTTP, URL credentials, queries, fragments, manager credentials or environment proxies. Use trusted operator-controlled URLs and restrict egress; there is no network allowlist. Rollback uses an installed local file. This is target-side delivery, not remote shell access.

### Signed schema compatibility

Operator builds record a baseline fingerprint and an ordered chain of migration checksums in `state_schema`. Startup compares this with the compiled schema. Release planning compares the installed and candidate manifests, not a live database. Managed restarts and ordinary code rollback require identical known chains. A forward extension requires an offline upgrade with a rehearsed backup; older releases without a manifest require offline review. Divergent chains and shortening a known chain are refused. The ledger alone does not establish record compatibility.

For signed record models, inspect `incompatible_fields`, `new_public_fields` and `models_reversible` in the plan. Removing fields or models, changing types, adding required fields to an existing model, tightening optional fields or removing choices blocks activation even on an empty database. Use a new model name and keep the old contract while migrating. Adding optional fields or widening choices allows an offline upgrade, not a code-only rollback. Managed restarts and rollback require mutual compatibility and the same set of public fields. Review new public projections before offline activation: previously stored private values can become public. This comparison checks declarations, not live rows, business meaning or page content.

## PostgreSQL Operator transfer

Stop the service. Supply TERRA_SNAPSHOT_URL securely in the environment. Use a dedicated database, public schema and a role with full table visibility. For recovery, provision a separate empty database and set TERRA_RESTORE_URL to it. The CLI checks the connected database name. Use the same CLI and compatible PostgreSQL versions and encoding for both operations.

```sh
terra release snapshot --site company --database postgres:company --output state.pg --stopped --confirm
terra release restore --site company --database state.pg --sha256 "$HASH" --output postgres:trial --stopped --confirm
```

Record the returned SHA-256 separately. The Rust client streams binary COPY from a repeatable read transaction. No pg_dump or pg_restore required. Restore uses compiled DDL, not archive SQL; identity, migration history and checksum must match before commit. The format covers the current Operator schema, not roles, other schemas, server configuration or point-in-time recovery. Protect the unencrypted file, rehearse on an isolated instance, rotate compromised credentials and reconcile payment events before reopening traffic.

## Scheduled live snapshots (Linux)

```sh
terra release scheduled --site company --database /var/lib/terra-company/inbox.sqlite \
  --directory /var/lib/terra-copy-company --hours 24 --keep 14 --confirm --json
```

Run periodically as a dedicated backup user, not root or the site user. Create a private 0700 destination owned by that account per database. Grant read access only to the source and required SQLite sidecars. PostgreSQL uses `--database postgres:company` and TERRA_SNAPSHOT_URL. This is a point-in-time database copy via VACUUM INTO or a repeatable-read transaction; do not overlap migrations. No application files or temporary login credentials are included.

One invocation checks the interval (1–8760 hours; default 24) under a directory lock. Keep defaults to 0 (no deletion); 2–10000 retains that many copies after the next successful snapshot. Reserve the terra-state. filename prefix. Store the reported path and SHA-256 independently. Hash mismatch, foreign history and unsafe paths require investigation. Monitor failures, free space and snapshot age. Keep encrypted off-host copies and rehearse restore. Do not rely on this timer for a stopped pre-upgrade backup.

The optional deploy/terra-snapshot@.timer checks hourly. Review the matching service before enabling it: create terra-copy-company and a root-only /etc/terra/company/snapshot setting TERRA_SNAPSHOT_DATABASE to the absolute SQLite path. The default private network and AF_UNIX policy exclude TCP. Verify access on the actual host, including WAL mode, without granting the Runtime access to backups.

## Offline deployment

Create an installer-owned directory (0750, group terra-company), never writable by the runtime. Use a protected installer host or management namespace, not a public-facing CMS process. Stop the service and back up state before switching. For SQLite use `terra release snapshot --site company --database /absolute/inbox.sqlite --output backup.sqlite --stopped --confirm`; for PostgreSQL see the transfer below. For a stopped SQLite service pass both `--database /absolute/inbox.sqlite --backup /private/before.sqlite` to release activate or rollback to create a checked snapshot before switching. If backup fails, the selected slot is unchanged. Record the SHA-256 separately. Rehearse recovery with `terra release restore --site company --database backup.sqlite --sha256 "$HASH" --output restored.sqlite --stopped --confirm`. Use a new destination in a protected directory; this command never replaces the live database. Start an isolated instance against the restored path and verify submissions and audit records before changing the service configuration. Stopped is an operator assertion, not a service control command.

```sh
base=/opt/terra/company
terra release plan --directory "$base" --site company --verify-key "$PIN" --app app
# OLD = current (none initially), NEW = candidate.sha256
terra release activate --directory "$base" --site company --verify-key "$PIN" --app app \
  --expect "$OLD" --sha256 "$NEW" --stopped --confirm
# Start service
terra release probe --directory "$base" --site company --verify-key "$PIN" --socket /run/terra-company/http.sock
```

For an already running **Strict** site in the standard layout on Linux, `terra release rollout --directory "$base" --site company --verify-key "$PIN" --app app --expect "$OLD" --sha256 "$NEW" --confirm` is an alternative to manual stop, activate, start and probe. It requires a reviewed plan, root-owned protected directories, a healthy previous release, /usr/bin/systemctl and the template service and socket paths. The deployer holds the directory lock, stages the verified artifact, stops the unit, selects the new slot, starts and checks the exact release hash. A failed start or readiness check triggers a second stop, restoration and check of the previous release. ROLLED_BACK still reports failure; RECOVERY_REQUIRED means inspect manually. Failed slots are retained: use a higher sequence next time. There is downtime; crash recovery is not automatic. The recovery logic has fault-injection tests; this is not acceptance of a production host.

For persistent socket upgrades install both templates, set TERRA_SOCKET=systemd instead of a path, remove TERRA_PORT, and enable the matching terra-immutable@company.socket before starting its service. Configure the proxy upstream as unix:/run/terra-company.sock. Add `--socket-activation` to release rollout. Operator requires this mode and `--profile operator --backup /private/backup --backup-sha256 "$HASH"`. The installer checks the supplied digest, site ID, baseline version and migration ledger against the signed release for SQLite and native PostgreSQL snapshots. This cannot prove freshness, completeness or which database instance produced the copy; separately rehearse recovery. Keep the backup outside every writable site directory. No data restore is performed during automatic rollback. Use compatible migrations.

Systemd owns the queue during restart; On SIGTERM the listener stops accepting, allows 300 ms for incoming headers on accepted connections and then requests graceful HTTP shutdown. Slower or idle connections can still close. The live `python3 tests/socket_activation.py` rehearsal uses a temporary non-root user socket with two signed Operator versions and three restarts. Requests may wait. Queue overflow, long-running requests, proxy deadlines, incompatible migrations and startup failures can still interrupt service. This does not certify zero downtime or the privileged system-wide unit.

Use release status to inspect installed hashes. Each normal deployment requires a higher sequence. For rollback stop the service and use release rollback with the same options as activate and a previously installed earlier app, current hash and reviewed target hash. Restart and probe. This does not roll back data. Base schema 1 now has an additive migration ledger. Operator applies pending built-in steps in a transaction under a database lock. Missing, altered or newer ledger entries block startup; there is no automatic downgrade or project-supplied SQL. A rollback to a binary with fewer steps may require an offline restore. Preserve slots and external records of sequence numbers; removing release history weakens replay protection.

See deploy/terra-immutable@.service, deploy/immutable.environment and deploy/immutable.nginx.conf. Provision a distinct OS user and group per site, root-owned app and configuration, dedicated 0700 state directory and unique secrets. Grant the proxy group access to each intended socket only. The offline unit allows Unix sockets, not TCP PostgreSQL. Do not share writable directories. Set quotas and additional isolation as appropriate. A shared proxy or privileged host remains a common trust boundary.

### Interrupted managed switch

Before stopping or restarting a service the deployer durably records both installed hashes and the socket. An unresolved journal blocks new plans and slot changes. After an interruption inspect release status, check the selected current link and database, then bring the selected service back to readiness. Use `terra release probe --directory "$base" --site company --verify-key "$PIN" --socket "$SOCKET" --acknowledge "$CURRENT" --confirm` (add --profile operator where applicable). Only matching readiness on the recorded socket and the reviewed current hash clear the journal. This does not restart a broken service, repair data or prove business health. Do not remove the journal to bypass checks.

## Acceptance scope

tests/runtime.py, source_editor.py, immutable.py, commerce.py --browser and immutable_sites.py cover negative startup, conflicts, signatures, state continuity and four simultaneous samples. These are local checks, not a systemd deployment, load certification, full account portal, general schema migration or external security review.
