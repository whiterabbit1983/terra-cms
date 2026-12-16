# Teamwork, publication and recovery

[User guide](README.md) · [Русский](review.ru.md)

## Choose the right copy

| Need | Use |
|---|---|
| New page not yet visible | Save with **Published** off. |
| Prepare a replacement for a published article | **Working copy** shared with the editorial team. |
| Recover recent unsaved typing | **Recovery copies** for the current manager. |
| Undo a saved mistake | **Page versions** for selected fields; **History** for a whole site snapshot. |

## From author to publisher

1. Open a saved, published document in the full editor. Resolve any pending changes first. **Working copy** starts from the committed document or an existing shared copy, not text in another unsaved tab. Do not unpublish the original.
2. Edit the title, text, fields and SEO. If editing JSON, preserve keys you want to keep: replacing the fields object removes omitted local keys. Choose **Save draft**. In a private window the previous text should still be visible.
3. A publisher can assign an editor. Leave a private **Comment** with what to check. Save before submitting **For review**. During review, return the copy **For revision** to edit it again. A return resets approvals.
4. A different eligible reviewer checks the copy and selects **Approve**. The last text author cannot approve it. Follow the displayed role order; repeated roles need separate people. If the route changes, return and resubmit. Approval alone does not publish.
5. The publisher selects **Publish** and confirms. Reopen the public URL and check the new version. Publication consumes the copy, including its notes and assignment. **Delete draft** affects everyone working on it; it does not delete the live page.

**Direct saves can bypass optional review.** For mandatory review ask the operator to configure `TERRA_REQUIRED_REVIEW`. A sequence of approvers alone does not require staff to use the workflow. Check **Notifications** for assignments, review results and blocked actions. Do not send passwords in notes or notifications.

## Scheduled changes

Only the installation owner (`root`) can schedule an approved copy or cancel the job. Choose **Schedule publication**, set a future local date within 366 days and confirm. Check the publication calendar. A scheduled copy is frozen. To revise it, cancel the job first. The writer may process overdue jobs after a restart. If blocked, inspect the saved page, permissions, lease and review route before rescheduling.

## Avoid overwriting colleagues

- Presence is informative. To reserve a page, use **Lock → Reserve for 5 minutes**. Renew before expiration and release when finished. An administrator can release another person's reservation. A lease does not protect sibling order or other pages.
- If the server reports a conflict, keep the tab open. Copy the text and field values somewhere private. Compare with the current saved version, then reapply only your changes. Never overwrite the entire site to resolve a single text conflict. If the live document changed underneath a working copy, preserve the draft separately before discarding and recreating it.

## Recovery, from narrowest to broadest

1. **Recovery copies → Compare**: pick the right ID, time and tab. Recover into the editor, preview and save. These copies cover existing page titles, bodies and fields after a pause of about 1.2 seconds. They expire after 7 days, hold at most 50 copies per credential and do not cover new pages before first save, templates, structure or publication settings. Password replacement can make earlier copies unavailable.
2. **Page versions**: the administrator compares two saved revisions or a revision against the editor. Restore only the needed fields, preview, then save the page. To submit old title and body for review, choose **Prepare rollback** when there is no working copy. Review old text for private data first.
3. **History**: choose one of the last 50 site commits. Loading replaces the working snapshot. Check templates, settings, access policies and unrelated pages before **Save all**. This creates a new revision. Accounts, installed packages, external files and media are separate. For wider recovery, stop and involve the [operator](operations.md).
