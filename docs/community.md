# Community accounts, intake and architecture

## A1 · Share immutable page records across working snapshots

A page is copy-on-write. Cloning the site copies references, not every title, source and field map. Mutating a shared page detaches its record. Serialization and value comparisons remain compatible. The writer still holds a full current site in memory. tests/table_scale.py also records cumulative Linux peak child RSS.

## A2 · Reuse route and link tables when visibility and paths are unchanged

The commit path checks IDs and order, parent, slug, domain, format, suffix, resource targets, publication flags and windows, audiences and contexts before sharing derived routes and stable links. Other lookup caches remain snapshot scoped.

## A3 · Partition sorted windows and intersect sparse TV postings

Server table queries select the requested rank boundaries and sort only the returned window with a deterministic ID tie breaker. Small TV posting lists probe sorted role positions, not the reverse. Whole-selection operations still obtain all ordered matches. Counts and broad filters can still scan candidates.

## A4 · Move queued and interactive batch planning outside the write lock

Two bounded planners may prepare diffs against immutable snapshots while reads and other writes continue. The final validation and write remain serialized. Snapshot identity, initiating login and administrator authority are checked again after acquiring the lock. A concurrent change rejects the plan rather than silently rebasing it.

## A5 · Preview individual documents without loading the full workspace

The server editor now offers Markdown shortcuts and sandboxed text preview. Administrators preview HTML documents with the saved template and a local title/body overlay. Other roles see sanitized Markdown only. The full block canvas still uses /admin?workspace. Non-structural undo can reuse incremental text validation.

## 286 · Store private visitor profiles with revision checks

POST /account/profile with action read, then save with token and profile (display, first, last, city up to 128 bytes each, bio up to 2000). Session determines ownership. Rotation of the profile token prevents stale saves. Visitor revocation deletes the profile. Audit records omit values.

## 287 · Validate administrator-defined visitor attributes

In Visitors edit the account JSON and Save all. Example: {"fields":{"birthday":"date","city":"text","news":"checkbox","rating":"number"}}. Up to 16 optional keys, values stored as strings (checkbox 1/0, dates YYYY-MM-DD). The schema belongs to the revisioned site; personal data never does.

## 288 · Edit personal details and typed attributes from the visitor account

Logged-in visitors get native controls under /account. Fields are set through DOM properties, never evaluated as templates or markup. Saving replaces the profile; removed schema keys disappear on the next save. Do not repurpose field names for unrelated data.

## 289 · Verify visitor email inline using the recovery mailbox

Configured SMTP enables an inline password and one-time code flow. The confirmed recovery address is returned only to this visitor and cannot be set via profile fields. Codes expire in 15 minutes. No verification requirement is added to existing accounts.

## 290 · Collect typed profile fields during moderated signup

community.signup is an ordered list of required schema keys, e.g. ["birthday"]. Required checkboxes must be checked. Applicant values stay outside visitors until accepted and are deleted on rejection. Changing the schema does not revise old applications. Do not collect sensitive information or use self-asserted fields as permissions.

## 291 · Offer explicit automatic admission alongside moderated signup

Registration is still closed by default. Administrators may separately enable automatic approval (no group grants). This grants immediate access to branches for all signed-in visitors; moderation remains the default. Changing the mode does not approve the pending queue. Both modes keep the admission throttle.

## 292 · Inspect visitor sessions and disconnect other devices

/account/sessions lists up to 100 active sessions belonging to the caller, including start and approximate activity times. Revoke a single other session or all other sessions. Revoked sessions cannot be restored; regain access via verified recovery and a fresh login.

## 293 · Render private account sections from named text chunks

community.sections maps up to eight labels to unbound stored text chunks (8192 bytes each). Single-pass placeholders [[+name]], [[+display]], [[+first]], [[+last]], [[+city]], [[+bio]] and [[+custom.key]] insert personal data as text only. No nested evaluation or HTML. Output over 32 KiB is suppressed. Assign only sources intended for all visitors.

## 294 · Route sign-in and logout to available local documents

Optional community.after_login and after_logout are numeric resource IDs. Only published local documents without visitor or domain boundaries produce X-Terra-Next. The browser checks same origin. Unavailable targets and absent preferences preserve reload behavior; no external or request-supplied redirect.

## 295 · Add select, numeric, date and time controls to public forms

Select offers 1–32 distinct nonempty options. The server checks exact membership, finite numbers, calendar dates and 24-hour HH:MM. Existing forms omit the optional schema keys.

## 296 · Validate and progressively reveal dependent form fields

Optional when:["key","value"] targets an earlier unconditional select choice or checkbox value 1. Inactive controls are hidden and disabled, nonempty forged values rejected. Requiredness applies only when active. Without scripts labels explain the condition. Schema changes invalidate stale submissions.

## 297 · Keep optional form attachments inside the private submission

Enable attachment to accept a single small TXT, PNG or JPEG with JavaScript (95,990 raw bytes in the client, 128,000 encoded bytes including the type prefix on the server). Checks UTF-8 or bounded image decoding, max 2048 pixels per side. Download only through authenticated administrator inbox reads. No original filename or public URL. Stored with entry, removed with it. Treat received bytes as untrusted; no malware scanning or encryption at rest.

## 298 · Chain form processing with verified access and transactional notices

Optional handlers, in this order: trim (text/email/tel/textarea), verified (require a visitor with a confirmed recovery address), notice (root inbox), audit (receipt identifier), email (operator-configured SMTP). Choose any ordered subset. Omission retains legacy email alerts, [] disables them. The manager accepts comma-separated names or - for none. Notice and audit commit with intake; configured form mail uses the durable delivery queue (stage 311). This does not certify any address typed in a form.

## 299 · Export filtered inbox pages and expire submissions on schedule

Administrator inbox exports one filtered page of 25 as JSON, excluding sender identifiers and attachment bytes. Export does not mark entries read. Optional retention_days 1–36500 per form, unlimited by default. Schedule the existing prune job. Cutoff uses UTC elapsed seconds and includes unread entries and files. Deleted definitions no longer supply retention rules. Backups and prior downloads are separate.

## 300 · Sketch club

[Club seed](../examples/club.json) is a five-page Russian sketching club. To try it, use a **new disposable installation** with this file as demo.json before setup. Do not replace a working database. Open registration in the visitor manager and choose moderation or automatic acceptance. Registration and moderation mode are operational settings, not imported from the seed.

- Visit /about, then /account. Apply with a login and preferred drawing medium. Save the generated password before leaving. With moderation, approve the application in the manager first.
- Sign in to arrive at /program. The /members exercise is for any signed-in visitor. Edit display name in /account and reload to see the personalized greeting. Signing out returns to / and removes access to /members.
- At /booking choose Причал to reveal the chair question. Рынок does not require it. The booking form accepts guests. Attach a small text or image file if desired. Root receives a receipt notice. In the manager, open the submission, download the file, or export the filtered page without files. Schedule prune to enforce the configured 30 days.
- Run `python3 tests/club.py` with the debug executable, Firefox and puppeteer-core available to Node. It uses an empty temporary database, enables automatic admission, tests member and manager flows, then reopens the database in strict mode. `tests/community.py` separately covers manual admission, local SMTP, revocation and rejected requests.

See [comparison and benchmark notes](review-300.md).
