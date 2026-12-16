# Troubleshooting

[User guide](README.md) · [Русский](help.ru.md)

**Preserve unsaved work first.** Do not repeatedly press Save, Import, Publish or Delete after a timeout. Compare the current site version and the affected page in another tab. Ask an administrator to inspect the journal and queue if the outcome is uncertain.

| Symptom | Check in order |
|---|---|
| Login rejected or 401 / 419 | Correct address for staff or visitors, current password, device clock and second factor. Reopen the login form. For a private page, sign in as a visitor. |
| Missing tool or 403 | Full vs lightweight workspace, role, branch and context, staff restrictions, form profile, mandatory review. For visitors check groups at all ancestors. |
| Preview works, public URL returns 404 | Correct domain, alias and suffix, saved revision, publication of page and ancestors, dates, trash, disabled context, redirect or mirror target. |
| URL works but page is missing from navigation or search | Menu flag and ancestors, template tag, list filters, language, indexing flags. Site search does not index all rendered template text. |
| Conflict / 409 | Compare versions, preserve edits, reload and repeat the review. An old approval is not valid for a new plan. |
| Locked / 423 | Check the lease owner. Ask them to finish or wait for expiry. For scheduled work inspect the blocked job. |
| Too large / 413 | Use individual saves, smaller independent groups or a smaller file. Check proxy and application limits. Do not split dependent parent and child edits blindly. |
| Validation failed / 422 | Read the server message. Check unique URLs including trash, required fields, compatible template, JSON, depth, dates, references and queue requirement. |
| Busy / 429 or 503 | Pause. Check job capacity, service readiness, backups, storage and logs. Verify whether a write happened before retrying. |
| Saved but old output persists | Check document ID, workspace save scope, scheduled replacement, domain, language and public vs signed-in view. Then check proxy, browser and CMS caches. |
| Missing mail | Confirm the submission in the inbox, check the address and spam folder, then ask the operator about SMTP, handlers and failed deliveries. Never send a password by email. |

## What to send to support

Include the time and time zone, workspace URL without sensitive query values, page ID, version, role, browser, exact steps, expected result and actual message. For a background job include its ID and state. Remove passwords, codes, cookies, tokens, private form data and personal information from screenshots and logs. A site export is not a suitable bug report.
