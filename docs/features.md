# Terra CMS feature reference

[User guide](guide/README.md) · [Project home](../README.md) · [Русский](features.ru.md)

[Large branch jobs, tree rules and index checkpoints](tree-next.md) · [Manager review and measurements](review-375.md)

[Copy selected branches, review restores and manage shared blocks](tree.md) · [Live tree and trash comparison](review-360.md)

[Independent editing, search and archive management](scaling.md) · [Live administrative comparison](review-345.md)

Edit nested layouts in the server workspace and recover previous image originals from the library. See [editing and recovery](storage.md) and the [live publishing comparison](review-330.md).

[Installation](operations.md) · [Extensions](extensions.md) · [Migration](migration.md) · [Product coverage](product-parity.md) · [Live MODX comparison](modx-live.md)

For large sites, use the [server workspace](table.md) to edit individual pages and blocks. See [storage, delivery and recovery](architecture.md) for deployment limits and the large-site experiment.

Try the [sketch club example](community.md#300--sketch-club) to see registration, private member pages, editable profiles and conditional booking forms. [Workflow comparison and measurements](review-300.md).

Terra is a content management system for sites organized as a tree of pages. Reuse a layout across a section, give editors access to specific branches, and preview changes before publishing. Russian is the default manager language. Use **EN / RU** to save your choice, or try English navigation and core editing controls at `/admin?workspace&lang=en`. Some advanced dialogs and errors remain in Russian.

## Themes and components

Open **Extensions** in the full manager to browse three website themes. Install Folio, Orbit or Grove, preview it on a saved document and review the list of pages to switch. Installing a theme does not change existing pages. Confirming a switch changes published pages immediately.

Use component exchange to share selected templates, chunks, fields, models and preferences. Review any imported code first. [Component guide and examples](components.md)

## Work on a large site

Open **Table** from the lightweight tree or visit `/admin?table`. Filter pages, save a query and open one document without downloading the full workspace. Content, custom fields and SEO have separate save controls. Administrators can review up to 256 matching pages and confirm a change immediately or queue it. [Server workspace guide](table.md)

## Review pages in bulk

In the full administrator workspace, open **Resource table** to compare pages across branches, choose columns, save a personal view and export filtered results. Select records and inspect the proposed values before committing. A separate recovery command restores selected pages from the preceding site revision. [Limits and examples](grid.md)

## Reusable layouts and lists

Build a shared layout with named slots, override selected sections, and reuse row templates with typed inputs. In **Catalog filters**, open the query builder to preview a filtered list, group it by a field, or rank similar documents. Copy the generated tag into a template or chunk. [Worked example and formatting reference](queries.md)

## Resource properties and SEO

Give a page a shorter menu label, a longer heading and a separate introduction. Review the search preview and choose social cards or structured data. Under **Addresses and errors**, configure address suggestions, opt in to permanent redirects and review duplicate metadata or pages without detectable inbound links. Bulk edits stay in the workspace until saved. [Resource and SEO guide](seo.md)

## Image library

Organize public images in folders, label them, filter the library and edit metadata in batches. Crop, rotate or mirror a separate copy. Check duplicate files and possible uses before replacing an original. Replacement keeps its address but changes the image wherever it appears. [Image library guide](media.md)

## Staff access

Use **Profile** to edit your name, job title and avatar. Administrators can open **Users** to organize staff into nested groups, restrict manager tools, inspect a role on a page and review access changes. Assign a substitute during an absence without sharing a password or transferring approval rights. [Staff guide](staff.md)

## Personal workspace

- Choose a light or dark theme, place navigation on either side or hide it. On narrow screens the editor opens first.
- Press **Ctrl+K** to search, or type `>` in the search box to list commands. **Alt+1**, **Alt+2** and **Alt+3** focus the tree filter, active tab and editor.
- Pin up to 16 pages, elements and tools in **Favorites**. Turn on **Recent** to remember the last 16 pages and elements. Recording starts off and can be stopped or cleared separately.

[Workspace checks and interface files](review-180.md)

## Try it locally

After checking the [prerequisites](operations.md#local-setup), run:

```sh
git clone https://github.com/whiterabbit1983/terra-cms.git
cd terra-cms
./start.sh
```

Open the [demo site](http://127.0.0.1:8000/) or the [manager](http://127.0.0.1:8000/admin). The first launch generates an owner password in `storage/admin.key`. Keep it private. Running the same command again preserves the site.

## Your first page

1. Select the parent in **Pages** and choose **New page**. The parent and alias determine the address.
2. Enter a title and body, choose a template, and set any custom fields. You can switch between source and visual editing. Visual edits convert the body to formatted markup.
3. Choose **Preview**. This shows unsaved changes without making the page public.
4. Choose **Published** or leave the page as a draft. Optional start and end times use your browser's local time. Hiding a parent hides its descendants.
5. Click **Save page** (Ctrl/Cmd+S) to commit just this page. Other drafts stay in the current tab. **Save all** commits the whole workspace, including templates, categories and sibling order. Save new parent pages and templates before pages that depend on them.

The tree also supports filtering, copying, moving, sibling ordering and trash. Administrators can use **Page versions** to compare an earlier version with the editor, restore selected fields, preview the result and save just that page. Address, parent, access rules and publication state stay unchanged. **History** retains 50 whole-site revisions. Loading one replaces the editor state; save again to apply it. Accounts, installed extensions and files change separately and are not restored by page history.

## Task reference

### Pages, elements and site tools

- **Category permissions.** Under **Categories → Permissions**, allow reading, hide source or delegate editing existing templates and chunks. The nearest rule for the role wins. Staff use **Sources** and Save all. Grant markup editing only to trusted staff: shared layouts can affect the entire site.
- **Galleries.** Upload several images at once or drop them into the media library. Create a **Gallery** TV, choose images and edit their order, captions and alternative text. Use a [gallery chunk](tags.md#gallery) to link thumbnails to originals.
- **Dynamic templates.** Pass fields to chunks, select a chunk with `If`, iterate choices with `Each`, or mark a page dynamic with an uncached tag. See [examples](tags.md#arguments).
- **Repeating fields.** In **TV fields**, choose **Repeating rows**, name it `cards` and enter `title|price:number|photo:image` as options. Add, duplicate and reorder rows in the page editor. Render them with a [row chunk](tags.md#repeating-fields).
- **Drag and drop.** Save outstanding changes first. Drop a branch on the middle of a row to nest it, or near the top or bottom to insert it before or after a sibling. Confirm to commit immediately. Check inherited access and URLs after moving.
- **Field tabs.** In Forms, give each TV a label, a tab name and a numeric position. Unassigned fields stay under **General**. The layout can differ by role and template.
- **Branch settings.** Open **Branch settings** on a page, override a setting and Save all. `[[++brand]]` uses the closest override, then the global value. Remove the override to inherit again.
- **Dictionaries.** Translate a key in **Dictionaries**, save and use `[[%nav.home]]` in templates. A missing regional translation falls back to the base language, then Russian.
- **File-backed elements.** Place a trusted file in `storage/elements` and enter its relative path in the template, chunk, snippet or plugin editor. Clear the path to switch back to the stored code.
- **Redirects and errors.** Under **URLs and errors**, map a retired path to a page or select published pages for HTTP 403, 404 and 500. Active routes take precedence.
- **Dashboard.** Open **Dashboard** for saved content counts, upcoming publication events, accounts, assets, recent versions and request counters. Hide unused widgets in this browser.
- **Errors.** Search **Errors** by message, page or version. Repeated failures are grouped. Resolve an entry after fixing its cause; a new occurrence appears again.
- **Tasks.** Schedule cache clearing, expired session and recovery-copy cleanup, or element-file checks. Run once or repeat hourly, daily or weekly. The queue survives restarts.
- **Backups.** [Create and verify an offline backup](operations.md#offline-backups), then rehearse recovery into a new directory without replacing the live site.
- **Resource API.** [List, read and change pages](operations.md#resource-management-api) with a dedicated manager account. Changes require the current site version.
- **Signed repository.** Connect a [trusted repository](operations.md#signed-repository) and check the signature indicator before selecting an extension.
- **Large trees.** The manager groups pages by parent in one pass. Repeated anonymous reads can reuse a rendered page without rebuilding navigation and access views.

### Fields, contexts and presentation

- **Inherited fields.** Select **Inherit from parent** in a TV definition. Override the value on a child, clear it explicitly, or resume inheritance.
- **Field sources.** Use the page title, slug or a context setting as the live default of a text field. Select **Auto** to remove a local override.
- **Field output.** Choose date formats, thumbnail URLs, page titles or display labels separately from the value stored in the editor.
- **Action profiles.** Configure separate editor forms for a new page and an existing one. The first save switches the page to the editing profile.
- **Page formats.** Administrators can publish templates at .html, .txt, .xml or .json addresses. ID-based links follow the suffix.
- **Team dashboards.** Assign page counts and upcoming publications to a manager role. Each team sees only its readable resources.
- **Extension widgets.** Enabled packages can add a plain-text card to the administrator dashboard. The Stamp example includes one.
- **File editing.** When enabled by the operator, administrators can edit a linked element file in place. File changes take effect immediately, independently of page versions.
- **Context permissions.** Limit a custom manager role to selected domain roots, even when it can read all pages in those contexts.
- **Contexts.** Create a named site on its own domain, isolate its settings or temporarily disable the entire domain without unpublishing its pages.
- **Two-factor sign-in.** When [enabled by the operator](operations.md#two-factor-authentication), pair your account with an authenticator app. Keep the one-use emergency code separate from your password.
- **Focal cropping.** Select the subject of an image and save both a square and a landscape variant without modifying the original.
- **Dependency plans.** Review compatible versions before installing a new package and its missing dependencies in one operation. Activation remains manual.
- **Lightweight tree.** At more than 250 resources the manager opens a paginated tree. Search by title or #ID and view one resource without downloading the workspace.
- **Mirror presentation.** Keep the source presentation or use the mirror's own title, template and fields while sharing the source body.
- **Web link status.** Choose a 301, 302, 307 or 308 status on each link. Preview shows the code and destination without following the redirect.
- **Search metadata.** Add `[[Seo]]` instead of a title tag to emit page-specific metadata and social previews.
- **Crawler files.** Set the public origin and robots rules per domain in **URLs and errors**. Terra then serves `/sitemap.xml` and `/robots.txt`.

### Lists, forms and visual content

- **Resource lists.** List published descendants through a chunk with filters, sorting and a configurable limit.
- **Nested menus.** Render a nested navigation tree with a dedicated active-page chunk.
- **Breadcrumbs and pagination.** Show a breadcrumb trail and paginate resource lists without sharing query-specific results through the page cache.
- **Public search.** Search document titles and body text with a ranked, access-aware result list.
- **Public form builder.** Build public forms with server-side validation and a custom confirmation message.
- **Asynchronous intake.** Submit public forms in place with a live status and a native fallback.
- **Submission inbox.** Review, filter and erase submissions in an administrator inbox with optional email alerts.
- **Collection views.** Filter and sort repeaters and galleries, search their rows and exchange JSON in the editor.
- **Child resource table.** Find, sort, open and batch-manage child pages in a table inside the full editor.
- **Page blocks.** Compose pages with heading, paragraph, quote and library image blocks.
- **Walks showcase.** Explore [a walking-tour showcase](../examples/walks.json) with trip listings, price tables, search and an example inquiry. [Run it separately](walks.md).
- **Visual editing.** Format headings, quotes, code and ordered lists, link selections and insert library images with alternative text.
- **Custom block sections.** Define custom block types through a chunk and typed fields in the block palette.
- **Nested column layouts.** Compose responsive two- and three-column sections using built-in and custom blocks.
- **Shared block library.** Save reusable sections or entire layouts and insert independent copies in the same blocks field.
- **Named crop presets.** Define named media crop dimensions and generate stored variants around the focal point.
- **Responsive images.** Generate WebP alternatives for new JPEG and PNG uploads and copy responsive picture markup from the library.
- **Site preferences.** Group site settings into labeled, typed controls and validate branch overrides.
- **Translation workspace.** Manage translation groups, create draft copies in another language branch and emit alternate links.
- **Indexed word search.** Enable an in-memory inverted index with Russian and English stemming on search pages.
- **Catalog filter builder.** Build a catalog listing with choice filters, a numeric interval and filter-preserving pagination.
- **Moderated comments.** Accept comments from signed-in visitors and review them in an administrator moderation queue.
- **Extension sections.** Expose a queryable administrator report from an enabled extension.

### Large sites, updates and access

- **Lightweight element editor.** Edit a single stored element in a lightweight workspace with version checks and category access controls.
- **Large snapshot lookups.** Resolve IDs and routes through snapshot indexes and reuse visible links on sites without scheduled or restricted branches.
- **Scale and workflow review.** See the [workflow review and 10,000-resource measurements](review-75.md), including slower paths and reproducible tests.
- **Quick resource editing.** Edit titles and document bodies directly in the lightweight tree.
- **Indexed tree pagination.** Browse indexed role-specific branches with bounded result sizes.
- **Incremental search updates.** Retokenize changed documents instead of rebuilding a warm index after every edit.
- **Fragment caching.** Cache chunk output, including snippet results, separately from the page.
- **Per-page cache lifetime.** Disable caching or set a maximum lifetime for individual pages.
- **Document models.** Define named document models with a template and required fields.
- **Extension element bundles.** Review and install templates, chunks and public settings from a package.
- **Extension report forms.** Give administrator reports typed input controls with server-side validation.
- **Multiple repositories.** Browse up to four independently signed extension feeds in one catalog.
- **Coordinated upgrades.** Upgrade selected active packages and their dependencies in one reviewed transaction.
- **Resource permission matrix.** Narrow role grants by resource subtree with inherited action denials.
- **Role-required MFA.** Require TOTP enrollment and verification for selected manager roles.
- **Scheduled backups.** Schedule verified backups with a Linux timer and a shared file-write lock.
- **Restore rehearsal.** Reconstruct retained SQLite revisions and test maintenance on a disposable restore.
- **Large-site operational review.** See [50k and 100k measurements](review-90.md) and concurrent edit results.

### Storage, automation and extensions

- **Incremental document validation.** Skip structural validation when only document titles and bodies change.
- **Atomic configuration patches.** Save multiple settings and element sources together without sending the site.
- **Public page replicas.** Serve anonymous pages from additional processes synchronized with one writer.
- **Replica cache invalidation.** Propagate package activation and cache clears to public nodes.
- **Background search indexing.** Warm the stem index after startup or bulk updates without waiting for a query.
- **Document model handlers.** Attach a sandboxed renderer to a document model.
- **Document event vetoes.** Validate changes, address moves and scheduling with extension hooks.
- **Extension editor suggestions.** Review field suggestions from enabled extensions before applying them in the editor.
- **Group rollback.** Review and activate previous versions of several packages atomically.
- **Offline release management.** Stage verified executable builds and switch the active release atomically.
- **Audit exports and retention.** Filter by outcome, export matching events and opt into retention.
- **Bucket object moves.** Move individual public objects within a dedicated bucket without overwriting existing keys.
- **Automatic named crop regeneration.** Regenerate named crops at saved focal points after preset changes.
- **Mixed workload benchmark.** Review the [optimized mixed workload](load-104.md) on 100,000 resources.
- **Workflow audit after stage 104.** Read the [updated workflow audit](review-105.md) and two-path migration replay.
- **Independent element history.** Retain individual versions of stored templates, chunks, snippets and plugins.
- **Source comparison and restoration.** Compare saved sources and restore a selection or the whole version into the editor.
- **File source archives.** Recover prior deployment file contents before overwriting a bound source.
- **Post-commit extension events.** Dispatch a separate notification after a site revision commits.
- **Delivery retries and recovery.** Retry unacknowledged commit events and review failed deliveries in maintenance.
- **Signed commit webhooks.** Send commit counts to a fixed endpoint with signed, retryable requests.
- **Standalone extension pages.** Open a package report and its controls directly without loading the complete site.
- **Extension state.** Persist a bounded extension state map using explicit administrator saves.
- **Extension-validated TV controls.** Assign a sandboxed validator to text, multiline, numeric or date controls.
- **Custom data response types.** Specify a custom suffix and safe MIME type for text, JSON or XML documents.
- **Core editor field layout.** Arrange the main page controls separately for each form profile.
- **Role workspace builder.** Build ordered shortcut bars for individual manager roles.
- **Configuration transfer.** Review and merge a portable configuration bundle without replacing live resources.
- **Controlled schema migrations.** Plan and verify versioned database changes before opening a release.
- **Development and recovery rehearsal.** Follow the [release rehearsal](review-120.md) from configuration review to a restored, running site.

### Editorial team, history and exchange

- **Shared working copies.** Keep an editorial title and body separate from the published document.
- **Editorial review.** Submit a working copy, return it for edits or approve and publish it.
- **Role-based review transitions.** Restrict individual workflow actions by role.
- **Editorial assignments.** Assign an editor and discuss a working copy privately within its editorial team.
- **Publication calendar.** Browse publication starts and ends by month and jump to a document.
- **Scheduled editorial publication.** Schedule an approved copy and cancel a pending replacement.
- **Scheduled text rollback.** Prepare a previous document revision for approval and timed restoration.
- **Batch TV updates.** Set or reset one template variable on a selection of resources.
- **Resource CSV exchange.** Review spreadsheet changes to existing document titles and bodies before saving.
- **Batch image maintenance.** Refresh selected crops and set shared alternative text for subsequent insertions.
- **Unused source candidates.** Find templates, chunks and library images that may no longer be in use.
- **Dependency explorer.** Inspect direct and indirect dependencies, reverse usage and cycles.
- **Internal link checks.** Check literal internal links against current anonymous routes without fetching destinations.
- **Pre-publication checks.** Validate an administrator workspace and review likely changes and reference issues before committing.
- **Multi-editor rehearsal.** Follow the [multi-editor rehearsal](review-135.md) across two browser sessions.
- **Working copy metadata.** Review template variables, other fields and SEO alongside the draft body.
- **Mandatory review.** Require approval for designated roles before changing published documents.
- **Sequential approvals.** Require distinct reviewers in an ordered chain of roles.
- **Manager notification center.** Receive administrator messages in a personal manager inbox.
- **Workflow notifications.** Receive transactional inbox updates about assignments, comments and publication.
- **Compare stored page revisions.** Compare any two retained revisions of a page without modifying the workspace.
- **Line-level comparisons.** Highlight deleted and inserted numbered lines in page and stored element comparisons.
- **Document editing leases.** Reserve a page for five minutes and release or renew its editing lease.
- **Active document editors.** See which other managers have recently opened the same document.
- **Drag-sort editor forms.** Drag core controls and variable rows into the desired form order.
- **Create documents from CSV.** Create unpublished document trees from a separate CSV format.
- **Import tree preview.** Review the proposed hierarchy and server-calculated paths before staging imported resources.
- **Branch exports.** Download non-overlapping resource branches in a portable JSON bundle.
- **Reviewed branch import.** Import reviewed branches with fresh resource IDs and unpublished defaults.
- **Cross-installation editorial rehearsal.** Follow the [two-installation rehearsal](review-150.md) from review to transfer and publication.

### Layout, navigation and concurrency

- **Drag-and-drop block ordering.** Reorder page blocks by dragging a block heading onto another card.
- **Inline block preview.** Inspect unsaved blocks in the actual page layout from inside the editor.
- **Nested block groups.** Group blocks inside semantic sections or plain containers alongside column layouts.
- **Section appearance.** Adjust section padding, content width, background and text alignment.
- **Responsive block visibility.** Choose whether to display each section on phones, tablets and desktops.
- **Curated section sets.** Save selected, nonadjacent blocks as a named library set with layout and responsive choices.
- **Linked global blocks.** Link a library set to multiple pages and update its placements together.
- **Visual page canvas.** Edit text directly on a rendered page in the manager without changing the public site.
- **Template variables on the canvas.** Edit compatible template variables at their rendered positions in preview.
- **Source highlighting.** Edit stored sources with synchronized line numbers and optional syntax colors.
- **Tag completion.** Complete tag names, variables, chunks, settings and snippets with Ctrl+Space.
- **Source search and replacement.** Review literal replacements across selected stored sources before staging them.
- **Workspace tabs.** Switch between open pages and sources without discarding buffered edits.
- **Personal workspaces.** Save your open targets and recall them on another browser.
- **Pottery studio showcase.** Explore the [six-page studio example](studio.md) with a course catalog, linked sections and a booking form.
- **Categories.** Use **Categories** to create, move and rename nested categories. Assign elements in their editor. Search matches parent names too. Save all to publish the tree.
- **Search** (Ctrl/Cmd+K) finds pages by ID, title, alias, body and fields, including unsaved edits. Administrators can also search element names, categories and source. Type a category in the element editor or select an existing one.
- **Bulk actions** work on a saved workspace. Select pages to publish or unpublish, or move, trash and restore branches. Moving a branch preserves its internal tree. Restoring a branch also restores previously deleted descendants. Confirmation applies the operation immediately, in one revision.
- **Concurrent edits.** With no other local edits, changes to different pages can be saved independently. If two people edit the same page, review the comparison and choose between conflicting values. Merging updates your editor, not the live site. If other drafts are open or the page is no longer available, copy your changes before reloading.

### Resource types

Choose a type in **Resource type**. A document has its own body. A link redirects to a page ID or an external web address. A mirror shows another page at a second address without copying the content. A file-backed page reads a public text file on each request. Internal references follow page moves and stop serving a source that is no longer published.

## Reusable layouts

Templates define page structure. Chunks hold repeated sections such as a header or footer. Template variables (TVs) support short and long text, numbers, checkboxes, radio buttons, single and multiple choices, dates, times, colors, images and page links. Pick an image from the library or a resource from the tree. Page links follow address changes and render empty if the target is unavailable. Assign them to a template and provide defaults, or add a field to just one page.

```html
<html lang="[[*lang]]">
<title>[[*pagetitle]] · [[++site_name]]</title>
[[$Header]]
<nav>[[Menu]] [[Languages]]</nav>
<h1>[[*heading:trim]]</h1>
[[*content]]
<a href="[[~2]]">About</a>
[[$Footer]]
</html>
```

Create the referenced chunks and setting before using this example. Tags are evaluated in templates and chunks, not in page bodies. See the [tag reference](tags.md) for parameters, filters and extension calls.

## Tailor the editor

Under **Forms**, choose an editorial role and optionally a template. Rename the title and body labels, set starting text and field values, hide controls, or require specific template variables for publication. Choose **Apply**, then **Save all**. A template-specific form replaces the role's general form. Defaults apply to new pages, not existing content. Hiding a control prevents edits; it does not make the stored value confidential.

## Create a members-only section

1. Under **Visitors**, create an account with a group such as `partners`. Copy the generated password now. This account cannot open the manager.
2. On the section root, use **Visitor access** to require sign-in or select **Selected groups** and enter `partners`. Save the page. Children inherit the rule; their own rules can narrow access further.
3. Open a child page in a private window. Sign in there to continue, or visit [the account page](http://127.0.0.1:8000/account). Add `[[Account]]` to an existing header for a permanent sign-in and sign-out link.

Optional registration is off by default. In **Visitors**, choose **Open registration** to accept applications at `/account`. Applicants save their generated password once but cannot sign in until approved. Verify the applicant independently before granting access, even without groups. Closing registration stops new submissions without removing pending ones. A separate automatic admission mode allows immediate sign-in without groups. Check every signed-in-only branch before enabling it.

Group changes and revocations apply on the next request. This protects pages, not media: files and images remain public at their direct URLs. Do not store confidential documents in the public file manager.

For restricted attachments, open **Private files**, select a file up to 1 MB, specify visitor groups separated by commas and upload. Copy the resulting link into a page. Visitors must sign in at `/account` and belong to at least one listed group. File permissions are independent of page permissions. Changing the groups or deleting a file takes effect immediately.

## Managing a site

- **Languages and domains.** Set a language at a branch root to start a separate menu. Descendants inherit that context. Give translations the same `translation` field value to link them with `[[Languages]]`. The home page and its immediate children can have their own domains.
- **Access.** Administrators manage users, policies and extensions. Editors manage pages and upload images. Viewers can inspect the site and drafts. For narrower access, group resource branches under **Policies**, create a policy, save, then assign it under **Users**.
- **Files.** Insert images from the media library. Use **Files** to select a [configured source](operations.md#public-file-sources), search a folder and manage public files according to your role. For object storage, enter the full object path on upload. Folders appear automatically. Deleting a file takes effect immediately.
- **Extensions.** Install a reviewed package under **Extensions**, then enable it. Packages can provide tags, process a page or reject a change. Use **Catalog and updates** for locally reviewed releases. Enable required dependencies first. Updates and rollbacks require re-enabling. One previous version is retained.
- **Import and export.** Download a site snapshot or load one into the editor. Existing MODX content can be [converted for import](migration.md). Review the result before saving.
- **Recovery copies.** After a short pause, changes to the title, body and fields of an existing page are copied privately. Use **Recovery copies** to compare and restore selected fields from the last seven days. Tabs are independent. This does not publish or replace Save. Save new pages once before relying on recovery.
- **Passwords.** Staff can use **My password** and visitors can use `/account` to replace a known password. If [mail delivery](operations.md#recovery-email) is configured, verify an address while signed in. Use **Forgot password?** with your account name and that address to receive a single-use code. Otherwise ask an administrator to use **Reset password** under Users or Visitors. Save the generated password immediately. Previous sessions end automatically. The owner key is managed separately.
- **Sessions.** Administrators can use **Sessions** to review manager and visitor logins and disconnect a single browser. Other logins stay active.
- **Audit journal.** Administrators can open **Journal** and search by resource ID (for example `#42`), file path or other object name. Filter by actor, section and local dates. Page events include the site revision. Restoring content does not rewind the journal.
- **Caching.** Public pages are cached until the next site revision, package change or scheduled publication boundary. Administrators can clear the cache manually.

## Scope

Terra is inspired by MODX, not a drop-in replacement. Existing extensions and access policies do not transfer automatically. The local server is for evaluation, not direct public exposure. Read the [operations guide](operations.md) for limits, backups, access rules and verification.
