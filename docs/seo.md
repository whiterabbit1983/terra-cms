# Resource properties, addresses and discovery

The manager stores page presentation properties in the existing seo object so that working copies, form locks, revisions, optimistic edits and restricted-page masking continue to cover the values. New properties are omitted at their defaults.

## 226 · Add long titles, resource descriptions and introductions

Use [[*longtitle]], [[*description]] and [[*introtext]] (256/500/2000 characters). Resource description uses seo.summary, separate from the SEO meta description. Existing field values take precedence. No automatic HTML or tag evaluation.

## 227 · Separate navigation labels from page titles

Optional seo.menutitle (128 characters) replaces the label in flat and nested Menu, falling back to the page title. Nested menu chunks can read [[+pagetitle]] separately. This changes neither breadcrumbs nor the page title.

## 228 · Mark logical resource folders and filter listings by container status

An explicit logical folder can be empty, keeps its own URL and renders normally. Full workspace tree shows the marker. Resources and Catalog accept isfolder=1 or 0 and expose [[+isfolder]]. Unmarked pages can still have children.

## 229 · Control internal search and list visibility independently of menus

hide_search removes a page from both Search modes without changing indexing. hide_list omits it from Resources and Catalog. Both are per-page presentation, not security. Existing menu, noindex, publication and access checks remain in force.

## 230 · Suggest transliterated slugs while creating new documents

Add a page in the full workspace and type a title to suggest a lowercase Latin segment. Handles Russian, Ukrainian and common Latin accents. Sibling collisions and reserved names receive numeric suffixes. Editing the slug stops automation. Saved pages, imports, copies and API clients keep their existing behavior. Server path validation remains authoritative.

## 231 · Configure address suggestions for new workspace pages

Administrators can disable suggestions, select a separator, limit the stem to 12–96 characters or append the new ID. Apply under Addresses and errors, then Save all. Rules affect suggestions only; explicit aliases remain valid.

## 232 · Preserve retired public paths with opt-in transactional redirects

Enable remember under URL rules for 301s on aliases, moves and suffix changes including descendants. The writer compares anonymous before/after routes after authorization, before hooks. Only local paths, excluding domain-prefixed URLs, WebLinks, restricted or unavailable endpoints, occupied paths, existing rules and paths outside normal redirect limits. Over 256 additions rejects the commit. Target visibility is checked on each request. Browsers may cache 301s.

## 233 · Review and stage bulk SEO edits with server preflight

Addresses and errors → SEO: filter by title, #ID or missing description. Edit across batches of 20, confirm up to 100 changes in a clean workspace, run preflight and explicitly Save all. Published pages change on save. Save all also refreshes server-generated redirects before acknowledging the workspace.

## 234 · Preview the search snippet from unsaved page inputs

The page SEO panel shows an approximate address, title, description and character counts, including noindex and canonical overrides. Visual clipping at 60/160 characters never changes the stored fields. Search engines may rewrite these values; the template must use [[Seo]] for automatic output.

## 235 · Customize Open Graph and Twitter Card metadata

Social titles and descriptions fall back to SEO values. Choose website/article/profile for og:type and optionally summary or summary_large_image for Twitter. Both use the same validated image URL and optional alternative text. No external API or automatic image fetch.

## 236 · Generate typed Schema.org JSON-LD without raw script input

Select WebPage, AboutPage, ContactPage, Article, NewsArticle or BlogPosting. [[Seo]] emits JSON-LD from the SEO title or page title, plus supplied canonical, image and meta description. Article types include headline. This is a minimal vocabulary, not a guarantee of search engine rich results.

## 237 · Configure sitemap inclusion, modification dates and crawler hints

For a configured host, omit individual URLs or provide a real last modification date, optional change frequency and priority in 0.1 steps. Noindex, inherited visitor restrictions, publication and domain checks still take precedence. These hints do not determine ranking.

## 238 · Report repeated titles and descriptions by public domain

Open Addresses and errors → SEO duplicates from a clean workspace. Compare effective title fields and nonempty descriptions of anonymously visible regular HTML documents, excluding noindex. Groups ignore case, Unicode composition and repeated whitespace, and do not cross hosts. Up to 100 groups, 20 editor links each. Not a crawl of rendered output.

## 239 · Identify public pages lacking detectable incoming links

From a clean workspace, inspect non-root public HTML documents. Detect root-relative HTML and Markdown links, numeric tags in templates and nested literal chunk calls. Ignore self-links. Menu membership is a host-level approximation where a Menu tag exists. Traversal stops at 16 million source characters. Dynamic listings, conditions, contexts, external sources and redirects can cause false positives or negatives. No deletion, automatic modification or outbound requests.

## 240 · Verify SEO compatibility across upgrades, browsers and storage engines

- Run `cargo build --locked`, `python3 tests/seo.py`, `node tests/seo.cjs` and `python3 tests/browser.py --seo`. The latter requires Firefox and puppeteer-core. Set TERRA_TEST_DATABASE_URL only to an empty disposable PostgreSQL database for a separate HTTP run.
- For an upgrade rehearsal, leave TERRA_TEST_DATABASE_URL unset and run `TERRA_TEST_PREVIOUS_BINARY=/trusted/old/terra-cms python3 tests/seo.py`. The fixture saves a page through the older executable, stops it, starts the current binary on that temporary SQLite database and compares the public HTML byte for byte before testing new features. The local earlier optimized executable used in this rehearsal had SHA-256 `97fdcbf7bc67082e0d85c99e83a950822546177294787805cd432f26a4807d6d`. This tests one installation, not arbitrary downgrade compatibility.
- The HTTP fixture exercises escaped labels, unsupported settings, restricted configuration changes, no persistence on failed preflight, SEO-only audit records, typed metadata, publication changes, status codes, parent and child redirects, host-specific XML and strict restart. Firefox covers Cyrillic input, manual override, unsaved snippet preview, persistent redirects after a subsequent batch, duplicate detection and an unlinked page. Node fixtures cover collision handling, batch isolation, host boundaries and cyclic chunk links.
- No search engine, social network or live reference instance is contacted. Reports are advisory. Automatic redirects only cover the main site's unprefixed local paths, not host changes, and are not an automatic rewrite of stored links.
