# Sections, bulk changes and exchange

[User guide](README.md) · [Русский](bulk.ru.md)

**Start with a saved workspace.** Record the version and sample URLs. Back up before a large move, import or purge. Read the actual list of IDs, not just the number selected. If another edit changes the version, regenerate the review.

## Move or copy a branch

- **Move** keeps IDs. Drag a saved page onto the middle of a row to nest it, or onto an edge to reorder it. A successful drop commits immediately. Alternatively set **Parent**, use order arrows and **Save all**. Do not move a branch into itself or across a prohibited visitor boundary. Check descendant paths, inherited settings and menus afterwards.
- **Copy** allocates new IDs. In the full administrator workspace open **Resource table**. Select distinct roots, expand the review area, enter the destination parent ID and a suffix such as `-copy`. For the demo, copy `#3` into `#1` with child `#4`. Expect `/routes-copy` and `/routes-copy/pines` in the preview.
- Enter `*` for all eligible descendants, `-` for roots only or comma-separated IDs including every intermediate parent. To resolve collisions, enable free alias selection. Copies default to drafts outside the menu. **Preserve publication and schedule** can make copies immediately public. Check the final URLs and dates before confirming.
- **Remap Markdown and HTML links** covers literal root-relative inline links to copied documents, including quoted anchor attributes. Review query strings and fragments. External URLs, dynamic tags, arbitrary HTML blocks and links outside the selection require manual checks. Numeric redirects, mirrors and resource TV targets must be compatible with the selection.

## Two tables, different scopes

| Tool | Which records change? |
|---|---|
| Full **Resource table** | Selected IDs. Review parent, template, visibility, dates, local fields or literal replacement. Replacement includes source markup. Similarity is a hint, not proof of duplication. |
| `/admin?table` → **Change all matches** | All filtered records across pages, not only the visible page. For 1–256 matches, choose replacement, template, search visibility or previous-version recovery. |

Click **Review**, read before/after values and confirm immediately or enqueue. Undo is another review against the preceding revision, not a transaction rollback. Check the proposed changes carefully: newly created pages can go to trash. A CSV report from the grid is not the editable import format.

## Monitor a job

For reviewed grid copy, restore and purge, 257–1024 changed records require the queue. At most 32 copy roots and 256 explicitly selected grid IDs; the 8 MB branch bundle and 4 MB review budgets can impose smaller limits. Split large work into independent branches and regenerate each plan after the preceding commit.

1. Choose **Run in background**. Keep the initiating session active. In `/admin?table` expand **My background operations**. Match the job ID and version. Only waiting jobs can be cancelled.
2. The bar shows waiting, planning and confirmation/write phases, not a percentage of saved pages. A count is the size of the plan. **Done** means the commit succeeded. Refresh the table and any other open workspace before editing again.
3. For **Conflict** or **Expired**, reopen the latest version or sign in again and review. For **Interrupted** or **Error**, inspect current records and the journal before retrying. No automatic replay.

## Trash and permanent deletion

Use the leaf context menu or **Bulk actions** for branches. In the server table's **Trash** search by title, alias, `#ID` or parent. **Restore page** requires an active parent. **Restore branch** may revive a child deleted separately before its parent. Stored publication settings survive: check the whole list for confidential material.

**Delete permanently** removes selected trashed branches, not unrelated trash. Check incoming links, mirrors and resource TVs first. Remove or redirect references before repeating a rejected operation. There is no restore button after purge. Comments and working copies can be lost; historical rows and backups are not securely erased.

## Exchange data without overwriting a site

- **CSV exchange**, existing documents: export from a clean workspace and keep the original `version,id,title,content` header and numeric values. Use UTF-8, commas and text import without formulas. Preserve the leading apostrophe inside double quotes; double embedded quotes. Review against the same revision, stage the changes, then **Save all**.
- **New CSV tree**, up to 256 rows and 4 MB as for updates: use unique local keys. Parent `0` means the chosen destination. Example below creates unpublished pages. Check the preview and paths before saving.

```csv
key,parent,slug,template,title,content
1,0,"'news","'Base","'News","'Overview"
2,1,"'summer","'Base","'Summer","'Details"
```

- **Branch transfer**: export 1–32 disjoint branches, up to 256 resources and 8 MB. Exclude home, domain roots, restricted branches and static files. Prepare matching templates, models, TVs and media separately on the destination. Review fresh IDs and paths and confirm. Imported pages are drafts without menu, schedules or translation links. Protect the file: unpublished text is included.
- **Import** of a whole site snapshot is a different operation. Test on a copy. Inspect code, permissions and settings before saving. For legacy content see [MODX migration](../migration.md).
