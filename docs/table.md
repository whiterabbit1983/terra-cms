# Server resource workspace

Administrators can open **Корзина** to review single and recursive restores, inspect literal inbound references, or edit shared blocks centrally. See [tree operations and caveats](tree.md).

From the lightweight tree choose **Таблица** or open `/admin?table`. Unlike [the full editor grid](grid.md), this page does not load /admin/site. Submit filters with **Показать**. To keep them choose one of five slots and click **Запомнить**. Opening a title retrieves just that document. Changes to live pages can take effect immediately. Finish pending section edits before closing the editor.

Administrators: when there are at most 256 matches, expand **Изменить всю выдачу**. Review all affected IDs, including matches beyond the current page. Choose immediate confirmation or **Выполнить в фоне**. Stay logged in, inspect **Мои фоновые операции**, then refresh the list. A conflicting site revision requires a new review. This is not a recurring job or a way to bypass approval.

Example POST to /admin/v1/table with an authenticated manager session and CSRF header:

```json
{"offset":0,"limit":25,"filter":{"parent":2,"published":true,"sort":["title","-id"],"tv":"brand","value":"Terra"}}
```

Include the response version on subsequent pages. Dates in the document editor use Unix seconds, with zero meaning no boundary. TV inputs are stored strings, not display-formatted output. Use the full editor for visual blocks, resource type changes and advanced SEO.

## Lightweight block editing

Open a document, expand **Дополнительные поля**, request **Поля с блоками** and choose a field. Edit the local sequence using the row controls and **Сохранить TV**. The saved template determines compatible types. After changing templates, reopen the page to reload its schema. Edit nested sections, containers and columns inline. Choose a compatible shared set by name to link it. Detach to copy its rows locally. Use section controls for spacing, alignment, width, background and device visibility. Editing the shared definition itself requires the full workspace. Administrators can inspect the first 100 incoming structural and typed resource references. [Limits](scaling.md). Administrator block proof uses unsaved text and one field against the saved template. See [storage and validation paths](storage.md).

## 271 · Page resource summaries without loading the full workspace

Open /admin?table from the tree or full manager. POST /admin/v1/table accepts optional version, offset and limit (1–100, default 25). It uses the role and revision tree index. Counts exclude restricted rows and trash; no body or TV maps are returned. Reload after a 409.

## 272 · Intersect server filters for parent, template, menu and publication

filter.parent is a direct parent (0 for root). filter.template matches exactly. Optional menu and published booleans test stored flags, not effective public visibility. The default listing borrows the cached positions without copying them.

## 273 · Sort server rows by two ordered columns before pagination

filter.sort accepts up to two distinct keys: id, title, slug, template, parent and published. Prefix minus for descending order. Binary string ordering, then ascending ID for ties. Omit keys to retain tree order.

## 274 · Index exact local TV matches per committed snapshot

filter.tv names a TV, value is a raw local string up to 4096 bytes; absent values never match defaults. Lazy exact-value indexes retain up to four TV names. Above a 32 MB estimated key budget per TV the request scans instead. Results always intersect the current role positions. New snapshots start without those indexes.

## 275 · Search titles and slugs from a lazy snapshot index

Use #123 or a case-insensitive substring (filter.q, 256 bytes). Normalized title and slug labels are reused up to a 32 MB estimate; body:true also scans stored source without transferring it. Drafts are included when readable. This is not a public full-text search.

## 276 · Open and save a single document from the server table

Click the title to load GET /admin/v1/pages/{id}. POST /admin/v1/document with version, id and patch.section=document edits title, source, slug, parent, template, menu, publication and Unix bounds. No silent rebase. The server reconstructs other data and runs role, form, lease and direct publication checks. Specialized controls remain in the full editor.

## 277 · Save or reset an individual TV without posting the page

The TV section shows local raw values. Enter a defined compatible TV name and a stored string. Explicit reset removes the key; validation still applies. Independent forms do not submit each other's pending edits.

## 278 · Save SEO and presentation independently of document text

The SEO section updates title, description, menu label, long title, summary, introduction, noindex, hide-from-search, hide-from-list and container. Other SEO properties stay on the server. All fields in this section are required in the patch; conflicts leave browser input in place.

## 279 · Fetch permitted elements and settings only on demand

Opening Elements and settings requests the first 50 accessible names. Search by key prefix or substring and request one source explicitly. Reuses element permissions, excludes bindings and displays source as text. No site snapshot is fetched.

## 280 · Store five private server query definitions per account

POST /admin/v1/views with slot 1–5. Add filter to save, omit to read, or set clear:true. Validated definitions (up to 8192 serialized bytes) use existing account preference storage. They store criteria, not results or permissions. Reopening runs against current access and revision.

## 281 · Review bulk changes against the complete server query

Administrators can apply text replacement, template changes, search visibility and undo to 1–256 matches across all pages. Review first. POST /admin/v1/grid accepts filter instead of explicit ids, re-evaluates it and binds both criteria and exact results to approval. Changing a filter invalidates the plan. Review tokens issued by the previous binary must be regenerated.

## 282 · Queue approved resource batches on the authoritative writer

POST /admin/v1/queue takes the confirmed grid request. Receipt of an ID means queued, not committed. The worker starts checking after about three seconds, checks the initiating administrator login and revision and rebuilds the plan under the normal write lock. Up to 16 queued/running jobs. Pending payloads are in the database; secure backups. Logout or revocation before execution prevents applying a queued change. Interrupted running jobs are not replayed; inspect the revision and audit records. Use one writer only.

## 283 · Monitor personal queue states and cancel before claim

The table offers immediate or queued confirmation. My background operations polls while active. POST /admin/v1/tasks with {} lists the latest 25 for this administrator, or pass cancel:id to stop a queued request. An atomic state check returns 409 once claimed. Progress is phase-based, not an estimated percentage. Refresh the table after completion.

## 284 · Read only selected historical resources during grid recovery

Undo reads the preceding metadata, page order and latest immutable rows for selected IDs in one transaction. Historical membership distinguishes a new ID from missing data. Validates identity and completeness, then still checks the entire proposed site. Ordinary full history remains unchanged.

## 285 · Exercise server administration at 100,000 and 250,000 resources

Run `cargo build --locked`, `python3 tests/table.py`, `python3 tests/browser.py --table` (Firefox and puppeteer-core), then `cargo build --release --locked -j 4` and `python3 tests/table_scale.py --output /tmp/table.json`. The functional test defaults to a disposable SQLite directory, or accepts an empty disposable PostgreSQL database via TERRA_TEST_DATABASE_URL. Optional TERRA_TEST_PREVIOUS_BINARY uses an older executable to write an SQLite fixture first. The stage 270 release (SHA-256 0e448715f031eeef03249b6ee3a04ef189afa7014718a2ee4b057e77c265e0cd) and new debug executable returned identical public /about bytes on that fixture. This does not establish universal upgrade or downgrade support.

The browser test opens the table, saves and reloads a view, opens a single page, fetches an element only after expanding the section, saves content and SEO, queues a reviewed replacement and verifies the public result. Its network check starts after login navigation; the table workflow does not request /admin/site. Separate HTTP tests cover scope, indexing after edits, rejected writes, cancellation, session expiry, strict restart and saved view isolation.

### Local measurements

[Raw samples and executable hash](table-285.json). One loopback administrator client, optimized build, fresh SQLite on a shared Linux host. Each site has a root, 100 sections, short generated documents and a numeric price TV set to ID modulo 100. Six sequential requests per read case. The first request is shown separately from the median of the next five. Fixed order: role positions built by deep paging, labels by search and price postings by the exact TV query. Times include response parsing; expected IDs, counts and omission of bodies and fields checked on every response.

| Listing | 100k first / repeat (ms) | 250k first / repeat (ms) | Matches at 250k |
| --- | ---: | ---: | ---: |
| Last 25 in tree order | 31.61 / 2.20 | 65.57 / 1.99 | 250,000 |
| Title substring | 49.86 / 6.37 | 128.22 / 13.80 | 11 |
| Local TV = 17 | 24.86 / 4.37 | 46.04 / 6.85 | 2,500 |
| Publication then descending ID | 5.98 / 5.45 | 8.74 / 9.04 | 250,000 |
| Parent, TV and descending ID | 3.70 / 4.01 | 5.97 / 5.99 | 2,499 |

The last page contained 2,351 response bytes at 250k, excluding headers. The synthetic rows are short and the sort input is highly ordered. Search and sorting still inspect candidate rows; this is not database cursor paging.

Three cycles of literal replacement and recovery on the last 256 documents, using compact confirmations as in the [grid benchmark](grid.md). All review pairs, version increments and public end points plus one outside neighbor checked. Median milliseconds per request:

| Resources | Review replacement | Commit replacement | Review recovery | Commit recovery |
| ---: | ---: | ---: | ---: | ---: |
| 100,000 | 293.10 | 505.37 | 498.26 | 736.68 |
| 250,000 | 797.01 | 1,375.41 | 1,277.23 | 1,935.62 |

These write measurements are synchronous and exclude queue waiting. They are not paired comparisons with stage 270: fixtures now include a TV. Results illustrate the remaining cost of whole-site validation and snapshot updates, not saturation throughput, browser latency or reference performance.
