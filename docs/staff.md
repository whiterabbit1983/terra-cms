# Staff administration

Manager accounts and their staff settings are independent of public visitor accounts. All commands below are authenticated POST requests to /admin/staff with the manager CSRF token.

## 211 · Store private manager profiles with optimistic editing

Use Profile for your own display name, department and bio. Administrators may open another profile under Users. Read before saving; the current token is required. Profile fields are not authentication factors. Revocation clears the profile.

## 212 · Add staff names, job titles and public library avatars

Profile owners and administrators can select an existing media ID, or clear the avatar. It is a public file, not a private portrait store. Deleting the image does not rewrite profiles.

## 213 · Organize non-administrator managers in nested staff groups

Users → Staff groups. One assignment per account, up to 128 groups and eight levels. Remove only empty leaves. Commands carry a directory snapshot token and are administrator-only. This is separate from visitor memberships and page resource groups.

## 214 · Enforce inherited staff group restrictions on manager requests

Group restrictions are cumulative denials, never a new role. A child cannot undo an ancestor denial. Gates: upload (library uploads), files (public file manager), editorial (shared workflow including calendar). Existing sessions re-evaluate them per request. Public reads, role scope and visitor rules are unchanged.

## 215 · Add per-account gates for media, drafts, collaboration and direct saves

Combine individual restrictions with inherited ones. Media blocks image and folder listing, not public URLs or upload. Drafts covers private autosaves; team covers leases and presence. Direct blocks site commits outside shared publication, including single-page and source edits. These are server gates; controls may still be visible.

## 216 · Show an effective tool access matrix with restriction sources

The matrix combines role-level availability, inherited and individual gates. A check means access to the feature, not every operation or object. Page scope, publication rules, form locks and source-specific writes still apply.

## 217 · Inspect role scope for a page without impersonating a manager

Inspect evaluates one saved page against a base role, branch/context scope and denials. Returns read/edit/publish eligibility and mandatory review only, no content or session. Not a commit simulation; does not include staff gates, per-field rules or leases.

## 218 · Allow expiring exceptions within personal restrictions

An administrator may temporarily lift one individual denial for up to 30 days, never a group denial or the role ceiling. Set an absolute end time, or cancel. Replacing personal denials cancels the exception. Expiry is checked on each request; in-flight work may finish.

## 219 · Suspend manager accounts and revoke active sessions atomically

Block a non-admin to deny password login, invalidate manager sessions and clear presence/leases. Profiles, group memberships and credentials remain. Unblocking requires fresh login. This is not a visitor ban, credential rotation or cancellation of previously scheduled work.

## 220 · Enforce per-account session limits during login and administration

Set 1–16 manager sessions, zero for unlimited (default). A lower cap trims immediately. A successful new login takes priority over old sessions; ties among older ones use registry ID. Manager login and administration share the account lock. Visitor sessions are unaffected.

## 221 · Expose paged staff policy history from transactional audit records

Staff history shows successful directory changes, newest first in batches of 50. New records include the applied setting, never login or approval tokens. Existing audit retention and target truncation apply. Expiry is derived from time, not a separate event; this is not rollback.

## 222 · Append author-specific approval steps to the global review route

Administrators may append up to three publishing roles per non-admin author. Submission uses the last text author, not the submitter or assignee. A changed route requires return and fresh review, including for scheduled publication. Configure enough distinct eligible people. This does not make review mandatory for direct commits.

## 223 · Delegate assigned editorial tasks to a scoped substitute during absence

Select a substitute for up to 90 days. Existing and new tasks keep their original assignee. An eligible substitute appears in the shared editor and receives future task notices. Eligibility is checked against the page and current gates. No chains, delegated votes, new privileges or retrospective notification replay. Cancel or wait for expiry.

## 224 · Summarize editorial work, recent sessions and task failures for administrators

Users → Editorial activity. Manual refresh. Shows up to 25 shared drafts with blocked schedules first, 50 accounts active over the last 15 minutes and 100 actor/action aggregates from seven days of retained editorial audit entries. Login activity is approximate, not a time sheet. No draft bodies, comments or session handles in the report.

## 225 · Rehearse staff policies across restarts and competing changes

Run `python3 tests/staff.py` with the debug binary and a temporary installation. The same fixture can use an **empty disposable** PostgreSQL database via TERRA_TEST_DATABASE_URL. It exercises self-service isolation, role checks, cumulative restrictions, timed exceptions, caps, blocking, delegated notices, and a route change invalidating publication. Restart with strict schema checks and a global editor step; verify composition with the author's admin step and publish with two distinct approvers. Recreate an account only in the fixture to check cleanup. Two administrator sessions compete on a directory snapshot: one write succeeds, the other returns 409 and the winning restriction is verified.

Run `python3 tests/browser.py --staff` with Firefox and puppeteer-core. The fixture edits a profile and creates a manager, checks a page role, assigns a group, restricts upload and checks the matrix, history and activity panel.

**Operational limits.** Use unique permanent login names. Audit, approval and assignment references are names, not immutable identities. Revocation clears personal settings but not editorial history. The directory uses a content fingerprint, not a monotonic account-generation number. Reload it after membership changes. There is one authoritative writer; requests already authorized can finish. Blocking or changing a cap cannot recall data already read. The directory loads the whole staff roster; no large-organization capacity claim. This is a Terra-only workflow check.
