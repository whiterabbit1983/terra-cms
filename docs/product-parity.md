# Product parity: acceptance scenarios

[Manager audit 375](review-375.md) distinguishes replayed reference observations from Terra-only browser, queue, storage and load tests. See [tree rules and checkpoints](tree-next.md) for updated limits.

[Tree operations](tree.md) now include opt-in preservation of publication state and schedules. [Eleven recorded states](review-360.md) cover three duplicate configurations, recursive trash, restore and purge.

[Live manager processor review](review-345.md) covers draft creation, publication, duplicate visibility, trash and restore. See [incremental operations](scaling.md) for role checks, search and archival limits.

[Live check 330](review-330.md) compares a document with a chunk and text TV before and after an edit, unpublication and republication. [Stages 316–329](storage.md) describe independent writes, nested editing, image recovery and load-test boundaries.

Coverage is measured by editorial tasks, not by storage layout. A feature counts when a person can complete the task in the manager and see the expected result on the site. Matching table names, package formats and implementation details are not acceptance criteria. This is a working checklist, not a certification of full parity.

[Storage and operations](architecture.md) cover shared sources, replica reads, table block editing, media paging, form delivery retries and crash tests. The writer still holds the full snapshot.

[Visitor workflows](community.md) include private profiles, account sections, personal sessions, optional automatic admission and verified-mail form access. See the [stage 300 review](review-300.md) for boundaries and updated measurements.

[The server workspace](table.md) delivers a separate paged listing, scoped saved filters, deferred source reads, section-level saves and cancellable queued confirmations. It does not replace the full visual editor. The writer still maintains an in-memory site snapshot and serializes commits.

[Cross-branch administration](grid.md) provides personal column/filter layouts, selection, reviewed batch changes, duplicate suggestions, CSV reporting and one-revision recovery. The table still loads a full administrator snapshot, not an indexed server-side workspace. Similarity here compares body words, unlike the public listing tag that ranks by TV overlap.

[Template and query workflows](queries.md) cover named layout slots, chunk argument checks, reusable defaults, visual construction and bounded public listings. They do not execute arbitrary query code, implement a general expression language or import reference property sets. Performance measurements cover only Terra.

[Resource and SEO checks](seo.md) cover navigation labels, explicit folder classification, suggestions, old URL handling, social metadata, structured data and static reports. Logical folders do not impose a new routing hierarchy. This is not a new live comparison with the source system or third-party search services.

[Staff checks](staff.md) cover tool restrictions, advisory assignments and per-author review. Staff groups narrow a single role; this is not multiple role membership or arbitrary policy merging. Role inspection does not impersonate an account.

[Manager workspace checks](review-180.md) cover personal preferences, navigation, favorites, opt-in recent targets and narrow-screen editing. English currently covers core controls, not every panel or server diagnostic.

See the [version-pinned workflow comparison](workflow-review.md) for sources, evidence and gaps. See also the [live reference installation comparison](migration-fixture.md) for a limited two-installation migration and public HTTP test.

## Image library

[Media workflows and measurements](media.md) cover organization, copy editing, optimization, usage checks and in-place replacement. These virtual folders are not filesystem mounts. Original files are public and have no built-in binary version history.

## Components and website themes

See the [installation and switching checks](components.md). Signed guest packages and separate trusted component files support different workflows. This is not a reference transport package reader or a marketplace, and uninstalling a guest does not erase provisioned content.

## Resource scenarios

| User goal | Acceptance check | Current boundary |
| --- | --- | --- |
| Publish a document | Create a child, preview it and save just that page. Other unsaved edits must not appear on the site. | New parents and templates must already exist. Save all still commits the whole workspace. |
| Recover unsaved edits | Edit an existing page, wait for the recovery indicator, sign in again and compare the private copy. Check that the public response and site version did not change. | Title, body and fields only. Requires connectivity. |
| Restore one page | Compare a saved page version, select just the body, apply and save. Verify that newer title edits and other pages remain intact. | Administrators only. Publication, hierarchy, domain and access controls are not restored from the individual page. |
| Edit concurrently | Save independent pages in two tabs, then edit the same field on both sides. Choose a value in the comparison and verify nothing is published until the next save. | Automatic rebasing requires a retained base revision, unchanged page and elements, and no unrelated local edits. Additional fields are compared as a group. |
| Drag a branch | Drop onto the center of another page or its upper/lower edge. Verify descendant URLs, stale revisions and cycle handling. | Immediate confirmation, no outstanding edits. Home only accepts children. |
| Manage branches | Move nested selections, publish or hide selected pages, trash a branch and restore it. A denied change or invalid destination must prevent the entire write. | Bulk actions require a clean workspace. Home is excluded. Restoration includes previously trashed descendants. |
| Delegate markup | Grant editing on a parent category, override a child to read-only and verify denied source is absent from manager data. | Existing templates and chunks only. Other categorized elements support read or hide. |
| Find and group elements | Assign a category to a template. Search by category, source, resource ID or unsaved body text and open the result without losing other drafts. | Nested categories, grouped within each element type. Search covers active pages and, for administrators, templates, chunks, snippets, plugins and settings. |
| Build a gallery | Drop several images in the library, select them in a gallery TV, reorder and render thumbnail links through a chunk. | Standard thumbnail plus manually generated square and wide focal crops. |
| Maintain extensions | Discover a release in the catalog, update it, roll back and verify a required package cannot be removed while in use. | Operator-managed local directory or one signed remote feed, manual activation, one rollback slot. |
| Build dynamic templates | Pass a nested field to a chunk, select a branch for each option, and use an uncached tag. | Scalar nesting only. A dynamic tag disables whole-page caching. |
| Edit repeated data | Add two cards, duplicate and move a row, save and render each through a chunk. | One level of typed columns, not a MIGX configuration importer. |
| Enter typed values | Save multiple options, a date and a page reference. Check invalid dates and duplicate options are rejected and links respect visitor access. | Dates and times are separate local values. Page references emit URLs, not link markup. |
| Organize TVs | Set labels, tabs and numeric ordering, then sign in as the target role. Verify that locked fields stay hidden across tab changes. | TV area only, core controls stay in place. |
| Override settings | Set the same key globally and on a branch; verify inheritance and a mirror outside the branch. | Applies to rendered settings, not server configuration. |
| Translate interface labels | Define a regional translation, a base-language key and a Russian fallback. Check parameter escaping in a child page. | Public templates and chunks only. |
| Bind an element | Link HTML and script files, edit a chunk on disk, then detach it to restore the stored version. | Private deployment directory only. Editing requires server opt-in. |
| Retire a URL | Map a legacy URL, move its target, restrict access, and check that unauthorized visitors never receive a target URL. | Internal page IDs only; no wildcard matching. |
| Review dashboard | Hide one widget and refresh. Check publication dates and changes in request counters. | Process counters are admin-only and restart with the application. |
| Diagnose failures | Request a missing file-backed page twice, check the grouped incident and resolve it. | Bounded to 500 incident groups. No raw request capture. |
| Schedule maintenance | Submit an immediate check, restart with a pending periodic job, verify completion and cancel the periodic job. | Fixed set of maintenance jobs; no arbitrary scripts. |
| Recover from a backup | Verify a bundle, reject corruption and existing destinations, start a restored copy and inspect persisted tasks and rendered content. | Offline operator tool; remote buckets require separate mirrors. |
| Integrate a resource client | Sign in without parsing HTML, list scoped pages, update one, reject a stale write and sign out. | Session-based v1 API for resources. |
| Verify remote extensions | Pin the publisher, select an update, reject changed bytes, expired catalogs and wrong keys. | One signed feed, optional dependency plans. |
| Read large sites | Verify page order after restart, tree moves, host-isolated cache hits and invalidation on content changes. | Streaming SQL reads, not lazy page loading or distributed invalidation. |
| Inherit a field | Change a parent banner, override or clear it on a child and resume inheritance. | Within one domain and publication view. |
| Bind text defaults | Change a parent setting and see the new value without editing the child. | Text and textarea only; mirrors use the source. |
| Format TV output | Store an ISO date and render it as day.month.year without changing editor data. | Fixed type-specific scalar formats. |
| Separate form actions | Reject immediate publication on creation, then protect menu state on update through the API. | Action profiles replace, not merge with, shared profiles. |
| Publish non-HTML pages | Change a page suffix, check ID links, cached MIME and rejection of malformed JSON. | Restricted MIME families, no custom headers. |
| Assign a dashboard | Grant a custom role only page counts and compare with its readable resources. | Restricted to editorial widgets, no administrative metrics. |
| Extend a dashboard | Enable Stamp, check text including angle brackets, disable it and confirm the card disappears. | Plain text, admin only. |
| Update a deployment file | Enable server writes, read an existing binding, edit it and reject stale edits. | Explicit administrator action; independent of revisions. |
| Limit manager contexts | Combine read-all with one domain, check inaccessible API records, denied moves and nested languages. | Custom manager policies, not tenant isolation. |
| Operate multiple sites | Add a domain draft, isolate settings, disable the domain and check other hosts. | Shared manager and element library. |
| Require a second factor | Enroll a manager and visitor, reject reused codes and confirm password reset preserves MFA. | Optional TOTP; one emergency code, no SMS. |
| Crop a library image | Select opposite focal points, compare results, confirm the original stays intact and deletion removes derivatives. | Two fixed public variants. |
| Resolve a package tree | Choose a lower compatible transitive version, reject a stale plan and install the full set atomically. | New catalog installs only; no automatic enable or upgrade. |
| Browse a large tree | Expand 50 children, search by ID, inspect one resource and open it in the editor. | Deferred branch and detail reads; full editor still loads the snapshot. |
| Style a mirror independently | Switch its presentation and verify that the article body follows source updates. | One selection for all metadata, not per-field merging. |
| Change redirect status | Save each supported status and unpublish a managed destination. | Unavailable destinations still return an error. |
| Edit search metadata | Preview a custom title, quotes, canonical URL and noindex. Reject non-web schemes. | HTML templates must include the Seo tag. |
| Publish crawler files | Configure two domains and check private, noindex and foreign URLs are absent. | Explicit origin per site. |
| Resource lists | List published descendants through a chunk with filters, sorting and a configurable limit. | Read-only; no raw SQL or cross-context selection. |
| Nested menus | Render a nested navigation tree with a dedicated active-page chunk. | Up to 16 levels and 1,000 items per menu. |
| Breadcrumbs and pagination | Show a breadcrumb trail and paginate resource lists without sharing query-specific results through the page cache. | Numbered links replace the query string. Query requests bypass shared caching. |
| Public search | Search document titles and body text with a ranked, access-aware result list. | Substring search without stemming or external indexing. |
| Public form builder | Build public forms with server-side validation and a custom confirmation message. | Forms are global. Optional verified visitor gate, one small private attachment, no CAPTCHA. |
| Asynchronous intake | Submit public forms in place with a live status and a native fallback. | No background retries or offline storage. |
| Submission inbox | Administrator reads, unread filter, deletion and SMTP alerts | Optional scheduled retention and paged JSON export; no assignment or delivery guarantee |
| Collection views | Filter and sort repeaters and galleries, search their rows and exchange JSON in the editor. | Up to 100 rows per field, without nesting. |
| Child resource table | Filtering, sorting, paging, batch selection | Full workspace data, not a remote grid |
| Page blocks | Compose pages with heading, paragraph, quote and library image blocks. | The table editor treats nested groups as units; edit their contents in the full workspace. |
| Walks showcase | Nine resources, contact workflow and HTTP assertions | Educational seed, not a reservation system |
| Rich text | Media insertion at selection, links, lists and block styles | Native editing commands vary by browser |
| Custom block sections | Define custom block types through a chunk and typed fields in the block palette. | Changing or deleting a schema requires migrating existing blocks first. |
| Nested column layouts | Compose responsive two- and three-column sections using built-in and custom blocks. | At most two layout levels and 100 total entries per field, including containers. |
| Block library | Shared, revisioned kits; administrator curation | Copied layouts are not linked to the original |
| Custom crops | Focal point and up to eight named PNG sizes | Manual regeneration; no arbitrary public resizing |
| Responsive media | WebP candidates and srcset markup | New JPEG and PNG uploads only |
| Site preferences | Typed administrative form and validation across scopes | No delegated editing of individual setting groups |
| Translation workspace | Manage translation groups, create draft copies in another language branch and emit alternate links. | Translations are manually maintained. No automatic language detection or machine translation. |
| Indexed word search | Enable an in-memory inverted index with Russian and English stemming on search pages. | One million indexed token occurrences, up to 128 bytes per token. Larger sites should use plain search or an external engine. |
| Catalog filter builder | Build a catalog listing with choice filters, a numeric interval and filter-preserving pagination. | TV options are public filter labels, not dynamically computed counts. |
| Moderated comments | Accept comments from signed-in visitors and review them in an administrator moderation queue. | Flat premoderated discussions without replies, notifications or guest posting. |
| Extension sections | Administrator reports with query and refresh | Read-only structured output, no third-party manager scripts |
| Independent element saves | Single-source transfer, permission checks, stale-save rejection | Server still validates the complete snapshot |
| Large sites | Indexed ID, path and stable link lookup; exercised on 10,000 pages | Full in-memory snapshots and site-wide validation remain |
| Follow-up review | [Recorded reference workflow replay and Terra scaling results](review-75.md) | No head-to-head performance comparison or completeness percentage |
| Quick resource editing | Edit titles and document bodies directly in the lightweight tree. | Full server validation; no automatic merging |
| Indexed tree pagination | Browse indexed role-specific branches with bounded result sizes. | One role-index build per cold lookup; no persistent search cursor |
| Incremental search updates | Retokenize changed documents instead of rebuilding a warm index after every edit. | In-memory only; copying postings costs memory |
| Fragment caching | Cache chunk output, including snippet results, separately from the page. | 8 MB total; up to 256 KB per fragment including overhead. Anonymous queryless requests only; disabled site-wide for branch restrictions, schedules and bound deployment files. |
| Per-page cache lifetime | Disable caching or set a maximum lifetime for individual pages. | Internal cache only, not a browser or CDN lifetime |
| Document models | Define named document models with a template and required fields. | Up to 64 declarative models; not executable resource classes |
| Extension element bundles | Review and install templates, chunks and public settings from a package. | No replacement of existing elements or automatic uninstall |
| Extension report forms | Give administrator reports typed input controls with server-side validation. | Transient report parameters; no arbitrary database writes |
| Multiple repositories | Browse up to four independently signed extension feeds in one catalog. | No fallback to unsigned sources or automatic rotation |
| Coordinated upgrades | Upgrade selected active packages and their dependencies in one reviewed transaction. | Manual version selection; one previous manifest per package |
| Resource permission matrix | Narrow role grants by resource subtree with inherited action denials. | Resource branches only; not a universal object ACL |
| Role-required MFA | Require TOTP enrollment and verification for selected manager roles. | Operator-defined policy; no automatic role provisioning |
| Scheduled backups | Schedule verified backups with a Linux timer and a shared file-write lock. | External timer; no remote snapshot orchestration or pruning |
| Restore rehearsal | Reconstruct retained SQLite revisions and test maintenance on a disposable restore. | Maintenance on disposable SQLite restores only |
| Large-site operational review | See [50k and 100k measurements](docs/review-90.md) and concurrent edit results. | Short local measurements, not a capacity guarantee |
| Incremental document validation | Skip structural validation when only document titles and bodies change. | Still compares snapshots and rebuilds routing data |
| Atomic configuration patches | Save multiple settings and element sources together without sending the site. | Server still validates the resulting configuration as a whole |
| Public page replicas | Serve anonymous pages from additional processes synchronized with one writer. | Single writer; not automatic failover |
| Replica cache invalidation | Propagate package activation and cache clears to public nodes. | Request-time DB checks; no CDN purge |
| Background search indexing | Warm the stem index after startup or bulk updates without waiting for a query. | In-memory per process; no persistent index |
| Document model handlers | Attach a sandboxed renderer to a document model. | Custom content rendering, not custom storage or routing |
| Document event vetoes | Validate changes, address moves and scheduling with extension hooks. | Pre-commit checks, not asynchronous notifications |
| Extension editor suggestions | Review field suggestions from enabled extensions before applying them in the editor. | Administrator-only; two supported fields |
| Group rollback | Review and activate previous versions of several packages atomically. | One retained version; operator selects the group |
| Offline release management | Stage verified executable builds and switch the active release atomically. | Local Linux executable slots; no download, schema downgrade or automatic restart |
| Audit exports and retention | Filter by outcome, export matching events and opt into retention. | No tamper-proof archive; prior backups are unchanged |
| Bucket object moves | Move individual public objects within a dedicated bucket without overwriting existing keys. | Dedicated bucket only; interrupted moves can leave both keys |
| Automatic named crop regeneration | Regenerate named crops at saved focal points after preset changes. | Previously cropped images only; eventually consistent URLs |
| Mixed workload benchmark | Review the [optimized mixed workload](docs/load-104.md) on 100,000 resources. | Paced loopback clients; not a production capacity estimate |
| Workflow audit after stage 104 | Read the [updated workflow audit](review-105.md) and two-path migration replay. | No new live reference run; no full parity claim |
| Independent element history | Retain individual versions of stored templates, chunks, snippets and plugins. | Excludes settings and external files; administrator-only |
| Source comparison and restoration | Compare saved sources and restore a selection or the whole version into the editor. | Text selection, not automatic three-way merging |
| File source archives | Recover prior deployment file contents before overwriting a bound source. | No monitoring of external editors; not atomic across SQL and filesystem |
| Post-commit extension events | Dispatch a separate notification after a site revision commits. | Site revisions only, not wall-clock publication transitions |
| Delivery retries and recovery | Retry unacknowledged commit events and review failed deliveries in maintenance. | At least once attempts; no ordering guarantee between retries |
| Signed commit webhooks | Send commit counts to a fixed endpoint with signed, retryable requests. | One operator-defined destination; no guarantee of exactly-once delivery |
| Standalone extension pages | Open a package report and its controls directly without loading the complete site. | Host-rendered controls only, no arbitrary scripts |
| Extension state | Persist a bounded extension state map using explicit administrator saves. | No arbitrary SQL, cross-package reads or implicit state migration |
| Extension-validated TV controls | Assign a sandboxed validator to text, multiline, numeric or date controls. | Native controls only; no package JavaScript |
| Custom data response types | Specify a custom suffix and safe MIME type for text, JSON or XML documents. | No arbitrary headers, executable scripts or automatic data conversion |
| Core editor field layout | Arrange the main page controls separately for each form profile. | Six controls in pairs; not arbitrary manager markup |
| Role workspace builder | Build ordered shortcut bars for individual manager roles. | Full workspace shortcuts, not a replacement UI |
| Configuration transfer | Review and merge a portable configuration bundle without replacing live resources. | Administrator-only; unsigned JSON, not a deployment trust channel |
| Controlled schema migrations | Plan and verify versioned database changes before opening a release. | Checks ledger integrity, not arbitrary drift in legacy tables |
| Development and recovery rehearsal | Follow the [release rehearsal](review-120.md) from configuration review to a restored, running site. | One build and disposable installations; not cross-release certification |
| Shared working copies | Keep an editorial title and body separate from the published document. | Includes fields and SEO; direct saves depend on the review policy |
| Editorial review | Submit a working copy, return it for edits or approve and publish it. | Not a mandatory site-wide approval gate |
| Role-based review transitions | Restrict individual workflow actions by role. | Fixed state graph, no arbitrary processor code |
| Editorial assignments | Assign an editor and discuss a working copy privately within its editorial team. | Advisory assignment, not a permission grant or exclusive lock |
| Publication calendar | Browse publication starts and ends by month and jump to a document. | Not a guarantee of public visibility |
| Scheduled editorial publication | Schedule an approved copy and cancel a pending replacement. | One task per document; approximate time, no change to the page visibility window |
| Scheduled text rollback | Prepare a previous document revision for approval and timed restoration. | Not a rollback of the complete resource or site |
| Batch TV updates | Set or reset one template variable on a selection of resources. | Raw values, no per-page expressions |
| Resource CSV exchange | Review spreadsheet changes to existing document titles and bodies before saving. | Separate format for creation; no deletion or cross-site update by ID |
| Batch image maintenance | Refresh selected crops and set shared alternative text for subsequent insertions. | No EXIF editing; regeneration is per image, not one transaction |
| Unused source candidates | Find templates, chunks and library images that may no longer be in use. | Library images only, not filesystem buckets; no automatic deletion |
| Dependency explorer | Inspect direct and indirect dependencies, reverse usage and cycles. | Static workspace sources, no runtime script analysis |
| Internal link checks | Check literal internal links against current anonymous routes without fetching destinations. | Static candidates only; not rendered HTML, external links or fragment anchors |
| Pre-publication checks | Validate an administrator workspace and review likely changes and reference issues before committing. | Does not render every route or include shared working copies |
| Multi-editor rehearsal | Follow the [multi-editor rehearsal](review-135.md) across two browser sessions. | Separate sessions and one writer, not a multi-writer deployment |
| Working copy metadata | Review template variables, other fields and SEO alongside the draft body. | No template, hierarchy or address changes |
| Mandatory review | Require approval for designated roles before changing published documents. | Does not restrict independent media or filesystem grants; review those separately |
| Sequential approvals | Require distinct reviewers in an ordered chain of roles. | One deployment-wide sequence; ensure sufficient staff before enabling |
| Manager notification center | Receive administrator messages in a personal manager inbox. | Manual refresh; no email or external delivery |
| Workflow notifications | Receive transactional inbox updates about assignments, comments and publication. | Account names identify participants; do not recycle manager names |
| Compare stored page revisions | Compare any two retained revisions of a page without modifying the workspace. | Read-only; one resource lifetime |
| Line-level comparisons | Highlight deleted and inserted numbered lines in page and stored element comparisons. | No automatic merging or word-level highlights |
| Document editing leases | Reserve a page for five minutes and release or renew its editing lease. | Volatile; tabs of one account share a lease. Not a substitute for version checks |
| Active document editors | See which other managers have recently opened the same document. | Best effort; recent activity, not real-time co-editing |
| Drag-sort editor forms | Drag core controls and variable rows into the desired form order. | Profile ordering only, not free positioning |
| Create documents from CSV | Create unpublished document trees from a separate CSV format. | Creates documents only, using existing template names |
| Import tree preview | Review the proposed hierarchy and server-calculated paths before staging imported resources. | Computed paths are previews, not published URLs |
| Branch exports | Download non-overlapping resource branches in a portable JSON bundle. | Unsigned content, not a complete site archive |
| Reviewed branch import | Import reviewed branches with fresh resource IDs and unpublished defaults. | No media copying, inline link rewriting or access-rule migration |
| Cross-installation editorial rehearsal | Follow the [two-installation rehearsal](review-150.md) from review to transfer and publication. | Two disposable sites, separate writers and databases |
| Drag-and-drop block ordering | Reorder page blocks by dragging a block heading onto another card. | Moving between lists is not supported |
| Inline block preview | Inspect unsaved blocks in the actual page layout from inside the editor. | Manual refresh; scripts are disabled in preview |
| Nested block groups | Group blocks inside semantic sections or plain containers alongside column layouts. | No arbitrary tag or attribute injection |
| Section appearance | Adjust section padding, content width, background and text alignment. | No raw user CSS or arbitrary HTML attributes |
| Responsive block visibility | Choose whether to display each section on phones, tablets and desktops. | Presentation only: hidden content remains in the response and is not private |
| Curated section sets | Save selected, nonadjacent blocks as a named library set with layout and responsive choices. | Sets are shared with all managers; do not include private material |
| Linked global blocks | Link a library set to multiple pages and update its placements together. | Top-level links only, bound to one blocks field; transfer the library separately |
| Visual page canvas | Edit text directly on a rendered page in the manager without changing the public site. | Not a public editing overlay; file templates, model transformations and indirect chunk tags need the regular editor |
| Template variables on the canvas | Edit compatible template variables at their rendered positions in preview. | Excludes image pickers, collections, indirect tags, filters and attribute editing |
| Source highlighting | Edit stored sources with synchronized line numbers and optional syntax colors. | Lexical hints, not parsing or validation |
| Tag completion | Complete tag names, variables, chunks, settings and snippets with Ctrl+Space. | Prefix matching only; no type inference or argument completion |
| Source search and replacement | Review literal replacements across selected stored sources before staging them. | Not regex-based and does not change deployed files |
| Workspace tabs | Switch between open pages and sources without discarding buffered edits. | One shared site buffer, not independent saves for every tab |
| Personal workspaces | Save your open targets and recall them on another browser. | One explicit saved tab set per manager; not a backup or simultaneous editing session |
| Pottery studio showcase | Explore the [six-page studio example](studio.md) with a course catalog, linked sections and a booking form. | Illustrative data; not a live reservation system |
| Tailor an editor form | Set a role-specific label, default text and hidden control. Verify that changing a locked field is rejected on save and a required TV blocks publication. | Forms match a role and optionally a template. Hiding a field does not restrict read access. |
| Restrict a public branch | Open a child anonymously, sign in with the right memberships, then remove a membership and retry without signing out. Check menus, mirrors, links and previously cached pages. | Invitation or moderated registration. Ordinary media remain public; typed-in links may still lead to a sign-in screen. |
| Change or recover a password | Replace a known credential or reset it as administrator. Verify old passwords and sessions fail, and memberships survive. | Self-service via previously verified email or administrator-assisted reset. The owner key is offline only. |
| Register as a visitor | Open applications, submit a name, check login is denied before approval, assign groups, then sign in. | Off by default. Manual approval by default; optional automatic admission without group grants. Mail verification is separate. |
| Disconnect a session | Sign in twice, disconnect one browser, verify the other still works. Check a visitor download after disconnection. | Visitors can revoke their own other sessions. Activity timestamps are approximate. |
| Audit changes | Filter the journal by actor, object, section and date. Follow an edit to its revision, and verify that a site rollback does not erase the activity record. | Administrators only. Tracking starts on upgrade; legacy snapshots do not reconstruct past activity. |
| Redirect visitors | Select **Ссылка**, enter a page ID and publish. Move the target; the redirect follows it. Preview shows the destination without navigating. | Defaults to 302; external destinations must use HTTP or HTTPS. |
| Reuse one article in another section | Select **Зеркало**, choose a source, publish, then change the original. The second URL shows the updated original without redirecting. | Source body, fields and template; mirror URL and navigation context. Mirrors cannot point at redirects. |
| Remove a linked source | Unpublish the source or a parent. Internal redirects and mirrors return not found. Republish to restore the references. | Resolve references before permanently removing the target. |
| Protect an attachment | Upload a private file, open its direct URL before and after visitor login, then remove the authorized group while the session is active. | Separate file permissions, no inheritance from pages. Up to 1 MB per attachment. |
| Use an object bucket | Upload a nested object, list its prefix, download through the CMS and delete it. Confirm overwrites and read-only writes fail. | Path-style S3, verified on temporary MinIO. No recursive folder moves. |
| Manage multiple sources | Configure dedicated directories, delegate writes to one role and browse another as read-only. Verify cross-source paths are rejected. | Manager permissions do not restrict downloads from public sources. |
| Publish from a file | Choose **Из файла**, select a public text file, and publish. Replace the file without saving the page; the next visit shows the change. | Public text sources only. A missing file returns not found. The file itself does not become private. |
| Migrate a section | Convert a sample export, load the snapshot and verify each resource type by visiting its URL. | Unsupported targets become unpublished drafts for review. Verified on a clean reference installation; rehearse with representative production content. |

Reproduce the public behavior checks with [the HTTP suite](operations.md#verification). The migration fixture is synthetic. Browser checks and side-by-side comparison with an existing site are separate from that suite.

## Remaining product gaps to verify or implement

- **Manager customization:** extend layout control beyond six core fields and predefined workspace shortcuts.
- **Access:** configurable account security policies beyond required TOTP.
- **Media:** cross-source object moves and reconciliation after interrupted copies.
- **Extensions:** automate signing-key rotation and maintain longer rollback history; upgrade selection remains manual.
- **Operations:** automated off-host replication and full application recovery checks.
