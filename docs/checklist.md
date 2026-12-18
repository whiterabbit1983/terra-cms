# Terra CMS 1.2.0-beta.1 — manual test checklist

[Русский](checklist.ru.md)

Build `7daf888`. Start at D01. The 224 IDs refer to these checks, not to development milestones. All boxes start unchecked. A passing automated test does not count as your manual check.

- `[ ]` — not tested; `[x]` — works. For anything else, leave the box open and add “Bug: …”, “Usability: …” or “Deferred: …”.
- Feedback format: **ID → steps → expected result → actual result → browser / OS**. Never share keys, private editor URLs, cookies or personal data.
- Keep a personal copy outside the repository. Before running `cargo clean`, move any trial projects you want to keep out of `target`.
- [Getting started and upgrades](testing.md) · [Runtime modes and limits](immutable.md) · [Classic CMS](features.md) · [CLI and agents](guide/agents.md)

## D — Development: editor and source files

From the repository root with a built `./terra`, create only the trial projects you do not already have. The examples use Russian content in both versions of this checklist. For a standalone binary, see the [setup guide](testing.md) and adjust the paths to your working directory.

```bash
./terra new target/trial-1.2.0-beta.1/company --starter business --language ru
./terra new target/trial-1.2.0-beta.1/store --starter shop --language ru
./terra new target/trial-1.2.0-beta.1/journal --starter portal --language ru
./terra new target/trial-1.2.0-beta.1/club --starter members --language ru
```

Start the preview and editor:

```bash
./terra dev --directory target/trial-1.2.0-beta.1/company --editor --port 8080
```

Open [the site](http://127.0.0.1:8080/) and the separate `Private editor` URL from the terminal. Stop the process with Ctrl+C before switching projects. Only edit trial projects.

- [ ] **D01** · Open the home page and select Services («Услуги» in the Russian starter). The URL changes to `/services` and the page loads without errors.
- [ ] **D02** · Open `pages/index.md` in the editor and change the text **without saving**. Preview shows your changes, while the site in another tab still shows the original.
- [ ] **D03** · Save the page. The change appears on the site without a server restart and in `pages/index.md` on disk.
- [ ] **D04** · Open History and select an earlier version. The file stays unchanged until you explicitly save. Save the restored version.
- [ ] **D05** · Create a draft with slug `trial` and parent ID 1. Its source file appears, but the public build must not serve the draft.
- [ ] **D06** · Try reusing the URL of another page under the same parent. The project must reject duplicate routes.
- [ ] **D07** · In Visual blocks, add two paragraphs, switch their order and duplicate one. Save and reopen the page to check the order.
- [ ] **D08** · Switch to source mode and back. Check the text, title and page ID.
- [ ] **D09** · Create a plain text component. Check that the project contains `component.json` and `template.html`.
- [ ] **D10** · Place the component next to the page content in the template. Preview page ID 1, save and check the home page.
- [ ] **D11** · Arrange the content and component in a row with columns. Compare narrow and wide windows, then reopen the layout in the designer.
- [ ] **D12** · Open the same file in two editor sessions. After you save in the first, the second warns you about the change without losing its draft.
- [ ] **D13** · Change the title in one session and the body in the other. Compare and merge should propose both edits. Saving is a separate step.
- [ ] **D14** · Change the same field differently in two sessions. Resolving the conflict requires a choice; cancelling preserves the draft.
- [ ] **D15** · Create a form, add a required field and reorder the fields. Apply still requires a separate save. Keep the form disabled for Strict.
- [ ] **D16** · Open the model designer in `journal`. The public view of `news` includes `title` and `summary`, but not `internal`. Cancelling leaves the file unchanged.
- [ ] **D17** · Open the translation editor. Add a key, select another dictionary for comparison and verify that the reference dictionary did not change.
- [ ] **D18** · In another terminal run `./terra status --directory target/trial-1.2.0-beta.1/company`. The changes should include the files you edited.
- [ ] **D19** · Run `./terra validate --directory target/trial-1.2.0-beta.1/company`. A valid project returns `valid: true`.
- [ ] **D20** · Stop the server and repeat the dev command with `store` instead of `company`. Open `/shop`. Products are visible, the out-of-stock item is unavailable and order submission is disabled.
- [ ] **D21** · Change a price in `store/inventory.json`. Reload the storefront and check that the amount is converted from kopecks to rubles. Restore the original price.

## B — Build and environment separation

Follow the [setup guide](testing.md). It creates **new** projects. Skip `new` for existing ones. Store keys separately from the source files.

- [ ] **B01** · Build `company` with the `strict` profile and a dedicated signing key. Check that `release verify` reports the correct site and profile.
- [ ] **B02** · Verify the application with the verification key of a different trial site. Verification must fail.
- [ ] **B03** · Start Strict. The home page loads, while `/admin`, `/office`, `/_terra/revision` and the draft URL return 404.
- [ ] **B04** · Edit a page source file. The running signed application should keep serving the original page until you deploy another build.
- [ ] **B05** · Try building `store` as Strict. The build must explicitly reject the dynamic catalog instead of silently omitting it.
- [ ] **B06** · Build and start `store` as Operator with a separate SQLite database. Check that `/shop` and `/office` are available but `/admin` is not.
- [ ] **B07** · Compare the verified application digest with the `x-terra-release` header from `/healthz`. They should match.

## S — Shop, Operator: store

Open `/shop` and `/office` on the running Operator, not on the Development server. Sign in with the trial operator token, not the signing key.

- [ ] **S01** · Select two products and change their quantities. The order total matches the sum of the line items.
- [ ] **S02** · Submit an order with invented contact details. It appears under Orders, but stock has not decreased yet.
- [ ] **S03** · Accept the order. Stock should decrease by exactly the ordered quantities.
- [ ] **S04** · Look up the order by its ID and open its history. Check that the status change is visible.
- [ ] **S05** · Reject another new order. Stock remains unchanged.
- [ ] **S06** · As the owner, cancel an accepted trial order that has neither been paid for nor shipped. Stock is restored exactly once.
- [ ] **S07** · Restock the unavailable item in Inventory. Reload the storefront and check that the item is available.
- [ ] **S08** · Try a different site’s token in `/office`. No orders or contact details are disclosed.
- [ ] **S09** · Stop the application, edit the home page, build with a higher sequence and start it with the same test database. The page changes but order history remains.
- [ ] **S10** · Stop the application and run the previous build with the same schema. The original page returns, and records and stock levels are preserved.

## P — Portal and forms, Operator: journal

Use separate keys and a dedicated database. Open Records in `/office`.

- [ ] **P01** · Try creating a `news` record without the required `title`. The invalid record must not be saved.
- [ ] **P02** · Fill in `title`, `summary` and `internal`. Save without publishing. The item should not appear on the home page.
- [ ] **P03** · Publish the item. The home page and `/api/records/news` show the title and summary, but not the contents of `internal`.
- [ ] **P04** · Edit the published summary. The updated text appears without rebuilding the application.
- [ ] **P05** · Archive the record. It disappears from the public feed.
- [ ] **P06** · In a separate copy of the project, enable a new form with a required email field, insert the supplied tag in a template and build Operator. An invalid email address is rejected.
- [ ] **P07** · Submit the form with `reader@example.org`. Check the submission in Office, close it and verify the audit entry.

## M — Member accounts, Operator: club

Use a dedicated database and HTTPS origin for secure cookies. Use fictional profiles and your own test images.

- [ ] **M01** · Issue an invitation in `/office`. Register at `/account` and store the access key privately.
- [ ] **M02** · Try using the same invitation again. A second registration is rejected.
- [ ] **M03** · Sign in with the key, then sign out. Private data should no longer be accessible.
- [ ] **M04** · Upload a private file. You can download it, but a different member cannot.
- [ ] **M05** · Upload a small PNG to the gallery. The public page does not show it before moderation.
- [ ] **M06** · Publish the image in Gallery and check the site. Hiding the image removes public access.
- [ ] **M07** · Post a comment. It appears publicly only after approval in `/office`.
- [ ] **M08** · Sign in to the same account in two browsers. Revoke all sessions. Both browsers must sign in again.
- [ ] **M09** · Rotate the access key. The old key fails and the new key works.
- [ ] **M10** · Suspend the member in `/office`. Sign-in fails and the member’s published material is hidden. Re-enable the member and check sign-in again.

## A — Optional developer and agent tools

[Commands and access](guide/agents.md). Do not give an agent the administrator key.

- [ ] **A01** · Compare `./terra starter list` with the options in `./terra wizard`. Create projects in empty directories.
- [ ] **A02** · Check `./terra commands --json` and `./terra schema page.get --json` for the command description and input fields.
- [ ] **A03** · Run `./terra docs show testing --limit 100`. The embedded guide opens offline.
- [ ] **A04** · Run `./terra agent list`. Editing source files does not require setting up an external client.
- [ ] **A05** · Create a project with `--agent codex` and inspect the generated configuration. It references the local executable and contains no passwords.
- [ ] **A06** · If you use MCP, check local mode. You can see project changes, compare files and validate the project, but cannot run arbitrary commands through MCP.
- [ ] **A07** · If you have another Git worktree, pass it via `--reference` together with `--editor`. Reviewing differences leaves the reference copy unchanged.

## C — Classic mutable CMS: separate installation with /admin

**Do not initialize the CMS in the repository root, in a demo project or next to a live database.** [Install in an empty directory](guide/release.md). These checks are for the classic manager, not the Development editor or Operator. The following sections use the [task reference](features.md), excluding historical reports as standalone checks. Some checks require additional roles, extensions, data or a dedicated environment.

- [ ] **C001** · Create a child page with a unique URL. Preview displays the changes, but a regular visitor cannot access the unpublished page.
- [ ] **C002** · Publish the page and check its URL. Then edit the text and save just this page.
- [ ] **C003** · Copy a test branch and move the copy under another parent. Check the URLs and hierarchy.
- [ ] **C004** · Move a test branch to the trash, then restore it. Check the parent, descendants and page availability.
- [ ] **C005** · Compare two revisions of the same page. Restore only the text and verify that the URL and permissions remain unchanged.

### Pages, elements and site tools

- [ ] **C006** · **Category permissions.** Under **Categories → Permissions**, allow reading, hide source or delegate editing existing templates and chunks. The nearest rule for the role wins. Staff use **Sources** and Save all. Grant markup editing only to trusted staff: shared layouts can affect the entire site.
- [ ] **C007** · **Galleries.** Upload several images at once or drop them into the media library. Create a **Gallery** TV, choose images and edit their order, captions and alternative text. Use a [gallery chunk](tags.md#gallery) to link thumbnails to originals.
- [ ] **C008** · **Dynamic templates.** Pass fields to chunks, select a chunk with `If`, iterate choices with `Each`, or mark a page dynamic with an uncached tag. See [examples](tags.md#arguments).
- [ ] **C009** · **Repeating fields.** In **TV fields**, choose **Repeating rows**, name it `cards` and enter `title|price:number|photo:image` as options. Add, duplicate and reorder rows in the page editor. Render them with a [row chunk](tags.md#repeating-fields).
- [ ] **C010** · **Drag and drop.** Save outstanding changes first. Drop a branch on the middle of a row to nest it, or near the top or bottom to insert it before or after a sibling. Confirm to commit immediately. Check inherited access and URLs after moving.
- [ ] **C011** · **Field tabs.** In Forms, give each TV a label, a tab name and a numeric position. Unassigned fields stay under **General**. The layout can differ by role and template.
- [ ] **C012** · **Branch settings.** Open **Branch settings** on a page, override a setting and Save all. `[[++brand]]` uses the closest override, then the global value. Remove the override to inherit again.
- [ ] **C013** · **Dictionaries.** Translate a key in **Dictionaries**, save and use `[[%nav.home]]` in templates. A missing regional translation falls back to the base language, then Russian.
- [ ] **C014** · **File-backed elements.** Place a trusted file in `storage/elements` and enter its relative path in the template, chunk, snippet or plugin editor. Clear the path to switch back to the stored code.
- [ ] **C015** · **Redirects and errors.** Under **URLs and errors**, map a retired path to a page or select published pages for HTTP 403, 404 and 500. Active routes take precedence.
- [ ] **C016** · **Dashboard.** Open **Dashboard** for saved content counts, upcoming publication events, accounts, assets, recent versions and request counters. Hide unused widgets in this browser.
- [ ] **C017** · **Errors.** Search **Errors** by message, page or version. Repeated failures are grouped. Resolve an entry after fixing its cause; a new occurrence appears again.
- [ ] **C018** · **Tasks.** Schedule cache clearing, expired session and recovery-copy cleanup, or element-file checks. Run once or repeat hourly, daily or weekly. The queue survives restarts.
- [ ] **C019** · **Backups.** [Create and verify an offline backup](operations.md#offline-backups), then rehearse recovery into a new directory without replacing the live site.
- [ ] **C020** · **Resource API.** [List, read and change pages](operations.md#resource-management-api) with a dedicated manager account. Changes require the current site version.
- [ ] **C021** · **Signed repository.** Connect a [trusted repository](operations.md#signed-repository) and check the signature indicator before selecting an extension.
- [ ] **C022** · **Large trees.** The manager groups pages by parent in one pass. Repeated anonymous reads can reuse a rendered page without rebuilding navigation and access views.

### Fields, contexts and presentation

- [ ] **C023** · **Inherited fields.** Select **Inherit from parent** in a TV definition. Override the value on a child, clear it explicitly, or resume inheritance.
- [ ] **C024** · **Field sources.** Use the page title, slug or a context setting as the live default of a text field. Select **Auto** to remove a local override.
- [ ] **C025** · **Field output.** Choose date formats, thumbnail URLs, page titles or display labels separately from the value stored in the editor.
- [ ] **C026** · **Action profiles.** Configure separate editor forms for a new page and an existing one. The first save switches the page to the editing profile.
- [ ] **C027** · **Page formats.** Administrators can publish templates at .html, .txt, .xml or .json addresses. ID-based links follow the suffix.
- [ ] **C028** · **Team dashboards.** Assign page counts and upcoming publications to a manager role. Each team sees only its readable resources.
- [ ] **C029** · **Extension widgets.** Enabled packages can add a plain-text card to the administrator dashboard. The Stamp example includes one.
- [ ] **C030** · **File editing.** When enabled by the operator, administrators can edit a linked element file in place. File changes take effect immediately, independently of page versions.
- [ ] **C031** · **Context permissions.** Limit a custom manager role to selected domain roots, even when it can read all pages in those contexts.
- [ ] **C032** · **Contexts.** Create a named site on its own domain, isolate its settings or temporarily disable the entire domain without unpublishing its pages.
- [ ] **C033** · **Two-factor sign-in.** When [enabled by the operator](operations.md#two-factor-authentication), pair your account with an authenticator app. Keep the one-use emergency code separate from your password.
- [ ] **C034** · **Focal cropping.** Select the subject of an image and save both a square and a landscape variant without modifying the original.
- [ ] **C035** · **Dependency plans.** Review compatible versions before installing a new package and its missing dependencies in one operation. Activation remains manual.
- [ ] **C036** · **Lightweight tree.** At more than 250 resources the manager opens a paginated tree. Search by title or #ID and view one resource without downloading the workspace.
- [ ] **C037** · **Mirror presentation.** Keep the source presentation or use the mirror's own title, template and fields while sharing the source body.
- [ ] **C038** · **Web link status.** Choose a 301, 302, 307 or 308 status on each link. Preview shows the code and destination without following the redirect.
- [ ] **C039** · **Search metadata.** Add `[[Seo]]` instead of a title tag to emit page-specific metadata and social previews.
- [ ] **C040** · **Crawler files.** Set the public origin and robots rules per domain in **URLs and errors**. Terra then serves `/sitemap.xml` and `/robots.txt`.

### Lists, forms and visual content

- [ ] **C041** · **Resource lists.** List published descendants through a chunk with filters, sorting and a configurable limit.
- [ ] **C042** · **Nested menus.** Render a nested navigation tree with a dedicated active-page chunk.
- [ ] **C043** · **Breadcrumbs and pagination.** Show a breadcrumb trail and paginate resource lists without sharing query-specific results through the page cache.
- [ ] **C044** · **Public search.** Search document titles and body text with a ranked, access-aware result list.
- [ ] **C045** · **Public form builder.** Build public forms with server-side validation and a custom confirmation message.
- [ ] **C046** · **Asynchronous intake.** Submit public forms in place with a live status and a native fallback.
- [ ] **C047** · **Submission inbox.** Review, filter and erase submissions in an administrator inbox with optional email alerts.
- [ ] **C048** · **Collection views.** Filter and sort repeaters and galleries, search their rows and exchange JSON in the editor.
- [ ] **C049** · **Child resource table.** Find, sort, open and batch-manage child pages in a table inside the full editor.
- [ ] **C050** · **Page blocks.** Compose pages with heading, paragraph, quote and library image blocks.
- [ ] **C051** · **Walks showcase.** Explore [a walking-tour showcase](../examples/walks.json) with trip listings, price tables, search and an example inquiry. [Run it separately](walks.md).
- [ ] **C052** · **Visual editing.** Format headings, quotes, code and ordered lists, link selections and insert library images with alternative text.
- [ ] **C053** · **Custom block sections.** Define custom block types through a chunk and typed fields in the block palette.
- [ ] **C054** · **Nested column layouts.** Compose responsive two- and three-column sections using built-in and custom blocks.
- [ ] **C055** · **Shared block library.** Save reusable sections or entire layouts and insert independent copies in the same blocks field.
- [ ] **C056** · **Named crop presets.** Define named media crop dimensions and generate stored variants around the focal point.
- [ ] **C057** · **Responsive images.** Generate WebP alternatives for new JPEG and PNG uploads and copy responsive picture markup from the library.
- [ ] **C058** · **Site preferences.** Group site settings into labeled, typed controls and validate branch overrides.
- [ ] **C059** · **Translation workspace.** Manage translation groups, create draft copies in another language branch and emit alternate links.
- [ ] **C060** · **Indexed word search.** Enable an in-memory inverted index with Russian and English stemming on search pages.
- [ ] **C061** · **Catalog filter builder.** Build a catalog listing with choice filters, a numeric interval and filter-preserving pagination.
- [ ] **C062** · **Moderated comments.** Accept comments from signed-in visitors and review them in an administrator moderation queue.
- [ ] **C063** · **Extension sections.** Expose a queryable administrator report from an enabled extension.

### Large sites, updates and access

- [ ] **C064** · **Lightweight element editor.** Edit a single stored element in a lightweight workspace with version checks and category access controls.
- [ ] **C065** · **Large snapshot lookups.** Resolve IDs and routes through snapshot indexes and reuse visible links on sites without scheduled or restricted branches.
- [ ] **C066** · **Quick resource editing.** Edit titles and document bodies directly in the lightweight tree.
- [ ] **C067** · **Indexed tree pagination.** Browse indexed role-specific branches with bounded result sizes.
- [ ] **C068** · **Incremental search updates.** Retokenize changed documents instead of rebuilding a warm index after every edit.
- [ ] **C069** · **Fragment caching.** Cache chunk output, including snippet results, separately from the page.
- [ ] **C070** · **Per-page cache lifetime.** Disable caching or set a maximum lifetime for individual pages.
- [ ] **C071** · **Document models.** Define named document models with a template and required fields.
- [ ] **C072** · **Extension element bundles.** Review and install templates, chunks and public settings from a package.
- [ ] **C073** · **Extension report forms.** Give administrator reports typed input controls with server-side validation.
- [ ] **C074** · **Multiple repositories.** Browse up to four independently signed extension feeds in one catalog.
- [ ] **C075** · **Coordinated upgrades.** Upgrade selected active packages and their dependencies in one reviewed transaction.
- [ ] **C076** · **Resource permission matrix.** Narrow role grants by resource subtree with inherited action denials.
- [ ] **C077** · **Role-required MFA.** Require TOTP enrollment and verification for selected manager roles.
- [ ] **C078** · **Scheduled backups.** Schedule verified backups with a Linux timer and a shared file-write lock.
- [ ] **C079** · **Restore rehearsal.** Reconstruct retained SQLite revisions and test maintenance on a disposable restore.

### Storage, automation and extensions

- [ ] **C080** · **Incremental document validation.** Skip structural validation when only document titles and bodies change.
- [ ] **C081** · **Atomic configuration patches.** Save multiple settings and element sources together without sending the site.
- [ ] **C082** · **Public page replicas.** Serve anonymous pages from additional processes synchronized with one writer.
- [ ] **C083** · **Replica cache invalidation.** Propagate package activation and cache clears to public nodes.
- [ ] **C084** · **Background search indexing.** Warm the stem index after startup or bulk updates without waiting for a query.
- [ ] **C085** · **Document model handlers.** Attach a sandboxed renderer to a document model.
- [ ] **C086** · **Document event vetoes.** Validate changes, address moves and scheduling with extension hooks.
- [ ] **C087** · **Extension editor suggestions.** Review field suggestions from enabled extensions before applying them in the editor.
- [ ] **C088** · **Group rollback.** Review and activate previous versions of several packages atomically.
- [ ] **C089** · **Offline release management.** Stage verified executable builds and switch the active release atomically.
- [ ] **C090** · **Audit exports and retention.** Filter by outcome, export matching events and opt into retention.
- [ ] **C091** · **Bucket object moves.** Move individual public objects within a dedicated bucket without overwriting existing keys.
- [ ] **C092** · **Automatic named crop regeneration.** Regenerate named crops at saved focal points after preset changes.
- [ ] **C093** · **Independent element history.** Retain individual versions of stored templates, chunks, snippets and plugins.
- [ ] **C094** · **Source comparison and restoration.** Compare saved sources and restore a selection or the whole version into the editor.
- [ ] **C095** · **File source archives.** Recover prior deployment file contents before overwriting a bound source.
- [ ] **C096** · **Post-commit extension events.** Dispatch a separate notification after a site revision commits.
- [ ] **C097** · **Delivery retries and recovery.** Retry unacknowledged commit events and review failed deliveries in maintenance.
- [ ] **C098** · **Signed commit webhooks.** Send commit counts to a fixed endpoint with signed, retryable requests.
- [ ] **C099** · **Standalone extension pages.** Open a package report and its controls directly without loading the complete site.
- [ ] **C100** · **Extension state.** Persist a bounded extension state map using explicit administrator saves.
- [ ] **C101** · **Extension-validated TV controls.** Assign a sandboxed validator to text, multiline, numeric or date controls.
- [ ] **C102** · **Custom data response types.** Specify a custom suffix and safe MIME type for text, JSON or XML documents.
- [ ] **C103** · **Core editor field layout.** Arrange the main page controls separately for each form profile.
- [ ] **C104** · **Role workspace builder.** Build ordered shortcut bars for individual manager roles.
- [ ] **C105** · **Configuration transfer.** Review and merge a portable configuration bundle without replacing live resources.
- [ ] **C106** · **Controlled schema migrations.** Plan and verify versioned database changes before opening a release.

### Editorial team, history and exchange

- [ ] **C107** · **Shared working copies.** Keep an editorial title and body separate from the published document.
- [ ] **C108** · **Editorial review.** Submit a working copy, return it for edits or approve and publish it.
- [ ] **C109** · **Role-based review transitions.** Restrict individual workflow actions by role.
- [ ] **C110** · **Editorial assignments.** Assign an editor and discuss a working copy privately within its editorial team.
- [ ] **C111** · **Publication calendar.** Browse publication starts and ends by month and jump to a document.
- [ ] **C112** · **Scheduled editorial publication.** Schedule an approved copy and cancel a pending replacement.
- [ ] **C113** · **Scheduled text rollback.** Prepare a previous document revision for approval and timed restoration.
- [ ] **C114** · **Batch TV updates.** Set or reset one template variable on a selection of resources.
- [ ] **C115** · **Resource CSV exchange.** Review spreadsheet changes to existing document titles and bodies before saving.
- [ ] **C116** · **Batch image maintenance.** Refresh selected crops and set shared alternative text for subsequent insertions.
- [ ] **C117** · **Unused source candidates.** Find templates, chunks and library images that may no longer be in use.
- [ ] **C118** · **Dependency explorer.** Inspect direct and indirect dependencies, reverse usage and cycles.
- [ ] **C119** · **Internal link checks.** Check literal internal links against current anonymous routes without fetching destinations.
- [ ] **C120** · **Pre-publication checks.** Validate an administrator workspace and review likely changes and reference issues before committing.
- [ ] **C121** · **Working copy metadata.** Review template variables, other fields and SEO alongside the draft body.
- [ ] **C122** · **Mandatory review.** Require approval for designated roles before changing published documents.
- [ ] **C123** · **Sequential approvals.** Require distinct reviewers in an ordered chain of roles.
- [ ] **C124** · **Manager notification center.** Receive administrator messages in a personal manager inbox.
- [ ] **C125** · **Workflow notifications.** Receive transactional inbox updates about assignments, comments and publication.
- [ ] **C126** · **Compare stored page revisions.** Compare any two retained revisions of a page without modifying the workspace.
- [ ] **C127** · **Line-level comparisons.** Highlight deleted and inserted numbered lines in page and stored element comparisons.
- [ ] **C128** · **Document editing leases.** Reserve a page for five minutes and release or renew its editing lease.
- [ ] **C129** · **Active document editors.** See which other managers have recently opened the same document.
- [ ] **C130** · **Drag-sort editor forms.** Drag core controls and variable rows into the desired form order.
- [ ] **C131** · **Create documents from CSV.** Create unpublished document trees from a separate CSV format.
- [ ] **C132** · **Import tree preview.** Review the proposed hierarchy and server-calculated paths before staging imported resources.
- [ ] **C133** · **Branch exports.** Download non-overlapping resource branches in a portable JSON bundle.
- [ ] **C134** · **Reviewed branch import.** Import reviewed branches with fresh resource IDs and unpublished defaults.

### Layout, navigation and concurrency

- [ ] **C135** · **Drag-and-drop block ordering.** Reorder page blocks by dragging a block heading onto another card.
- [ ] **C136** · **Inline block preview.** Inspect unsaved blocks in the actual page layout from inside the editor.
- [ ] **C137** · **Nested block groups.** Group blocks inside semantic sections or plain containers alongside column layouts.
- [ ] **C138** · **Section appearance.** Adjust section padding, content width, background and text alignment.
- [ ] **C139** · **Responsive block visibility.** Choose whether to display each section on phones, tablets and desktops.
- [ ] **C140** · **Curated section sets.** Save selected, nonadjacent blocks as a named library set with layout and responsive choices.
- [ ] **C141** · **Linked global blocks.** Link a library set to multiple pages and update its placements together.
- [ ] **C142** · **Visual page canvas.** Edit text directly on a rendered page in the manager without changing the public site.
- [ ] **C143** · **Template variables on the canvas.** Edit compatible template variables at their rendered positions in preview.
- [ ] **C144** · **Source highlighting.** Edit stored sources with synchronized line numbers and optional syntax colors.
- [ ] **C145** · **Tag completion.** Complete tag names, variables, chunks, settings and snippets with Ctrl+Space.
- [ ] **C146** · **Source search and replacement.** Review literal replacements across selected stored sources before staging them.
- [ ] **C147** · **Workspace tabs.** Switch between open pages and sources without discarding buffered edits.
- [ ] **C148** · **Personal workspaces.** Save your open targets and recall them on another browser.
- [ ] **C149** · **Pottery studio showcase.** Explore the [six-page studio example](studio.md) with a course catalog, linked sections and a booking form.
- [ ] **C150** · **Categories.** Use **Categories** to create, move and rename nested categories. Assign elements in their editor. Search matches parent names too. Save all to publish the tree.
- [ ] **C151** · **Search** (Ctrl/Cmd+K) finds pages by ID, title, alias, body and fields, including unsaved edits. Administrators can also search element names, categories and source. Type a category in the element editor or select an existing one.
- [ ] **C152** · **Bulk actions** work on a saved workspace. Select pages to publish or unpublish, or move, trash and restore branches. Moving a branch preserves its internal tree. Restoring a branch also restores previously deleted descendants. Confirmation applies the operation immediately, in one revision.
- [ ] **C153** · **Concurrent edits.** With no other local edits, changes to different pages can be saved independently. If two people edit the same page, review the comparison and choose between conflicting values. Merging updates your editor, not the live site. If other drafts are open or the page is no longer available, copy your changes before reloading.

## T — Staging and operations

These checks are optional for a first look. Do not run them on a live site. See [staging requirements](runtime-acceptance.md).

- [ ] **T01** · Take a snapshot of a test SQLite database and restore it to a new file. Start the application, verify the data and confirm that the old session no longer works.
- [ ] **T02** · Repeat the restore with an empty PostgreSQL test database and a dedicated role. Confirm that the role cannot access a neighboring site’s database.
- [ ] **T03** · Check the signature, sequence number and rollout plan. Replacing the reviewed artifact must block activation.
- [ ] **T04** · Check scheduled backups. Running the command again before the interval expires should not create another copy.
- [ ] **T05** · On Linux, verify the service restart and readiness on the Unix socket after switching builds.
- [ ] **T06** · On Windows or macOS, test registration, restart and removal of a trial service running under a dedicated account.
- [ ] **T07** · Check isolation between two sites: separate users, databases, directories, sockets, keys and HTTPS origins.
- [ ] **T08** · Only with a test SMTP server, verify email confirmation, single-use codes and account recovery.
- [ ] **T09** · Only in an authorized payment sandbox, check amount verification, reconciliation and transaction history. Do not make real payments or refunds.
