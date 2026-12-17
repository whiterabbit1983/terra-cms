# Formatting, reusable templates and resource queries

Use these features in authored templates and chunks. Values are data, not a way to inject template code. Scalar output is HTML-escaped. See [the tag reference](tags.md) for existing syntax.

## Worked catalog example

In the full manager, create a **number** TV called price and a **select** TV called topic. Assign both to the pages below resource 2. Create the following stored chunks:

```html
<!-- Card (start the source with the Params tag, not this comment) -->
[[Params? &title=`text` &tv_price=`number`]]<a href="[[+url]]">[[+title]] · [[+tv_price:money=`RUB`]]</a>

<!-- Section -->
<h2>[[+group:default=`Other`]]</h2>

<!-- Browse -->
[[Properties? &parent=`2` &tpl=`Card` &include=`price` &filters=`topic,price` &group=`topic` &groupTpl=`Section`]]
```

Set a numeric fallback for price and use its default output format. In a template, place:

```html
[[Catalog:use=`Browse`? &sort=`tv.price,title` &limit=`12` &paginate=`1` &arrows=`1`]]
```

Preview the template. The selected values constrain the rows before sorting, grouping and paging. Explicit arguments override Browse; field contents are not executed. Store the three chunks separately and omit the explanatory comments. The query builder generates a tag, not the underlying chunks.

## 241 · Extend Unicode text and comparison modifiers

`ucfirst` uppercases the first Unicode scalar, `collapse` joins whitespace-separated words, `words` counts them and ``slice=`2,5` `` takes five scalars from zero-based position two. `startswith` and `endswith` feed `then` and `else`. No byte slicing or raw HTML.

## 242 · Format calendar dates and Unix times deterministically in UTC

``[[*event:date=`%d.%m.%Y %H:%M:%S`]]`` takes YYYY-MM-DD at midnight or signed Unix seconds. Empty input stays empty. Default %Y-%m-%d. Only the six shown tokens and %% are supported. Invalid dates and unknown tokens fail rendering; no implicit server timezone.

## 243 · Format grouped decimal numbers and currency without floating point

``[[*amount:number=`2`]]`` and ``[[*amount:money=`RUB,2`]]`` use groups of three separated by spaces and a decimal point. Precision 0–6, defaults 0 and 2. Up to 64 bytes of signed decimal text, half away from zero. Currency is a three-letter uppercase label, not a conversion or currency registry.

## 244 · Generate bounded plain text excerpts from rendered content

``[[*content:excerpt=`120`]]`` removes HTML, normalizes whitespace and adds an ellipsis only when needed. It prefers complete words and falls back to scalar clipping for a single long word. Input up to 1 MB, output 2–2000 characters (default 160). The saved introduction is not changed.

## 245 · Combine two typed comparisons in conditional tags

``[[If? &value=`[[*price]]` &op=`gte` &is=`9` &value2=`[[*city]]` &op2=`in` &is2=`A|B` &logic=`and` &then=`Yes` &else=`No`]]``. Operators: truthy, eq, ne, contains, in, lt, lte, gt, gte. Ordered comparisons require finite numbers. Both conditions are evaluated; logic is and/or/xor. negate=1 inverts the result. Only value and value2 interpolate scalars, never branch names.

## 246 · Inherit stored layouts with named chunk overrides

Parent: ``<main>[[Slot? &name=`body` &fallback=`Default`]]</main>``. Child source consists solely of ``[[Extends? &base=`Parent` &body=`Feature`]]``. Nearest override wins. Up to eight stored parent levels, 32 slots, 4096 bytes per declaration. Cycles, missing parents and unknown override chunks fail validation. No file-bound parents. Child TV assignments remain independent; this does not inherit direct template feature flags such as comment submission.

## 247 · Validate typed chunk inputs before rendering their body

Start a chunk exactly with ``[[Params? &label=`text` &amount=`number` &sale=`bool?`]]``. Types: text (64 KB), integer (i64), finite number, bool (0/1), id (positive u32), date (YYYY-MM-DD). A ? suffix permits omission. Up to 32 declarations. Extra keys such as row projections remain available. Validation is at render time; preview before publishing.

## 248 · Reuse named property sets in chunk and listing calls

Store ``[[Properties? &amount=`10` &label=`Standard`]]`` as a dedicated chunk named Prices. Use ``[[$Offer:use=`Prices`? &label=`Special`]]``. Explicit values win, then the first set, before normal scalar interpolation and type checks. Also supported on Resources and Catalog. One declaration per set, at most 32 entries and 16 KiB. No recursive set inclusion.

## 249 · Build and preview resource queries visually in the manager

Open Catalog filters → Query builder. Select a parent, row chunk, optional template/model/folder, TV comparison and output fields. Generate a copyable tag or preview with the parent document and a temporary stored-template replacement in a sandbox. No changes are saved. The preview uses manager visibility and may load external assets.

## 250 · Order resource lists by multiple fields and numeric TVs

`` &sort=`tv.price,-title,id` `` accepts up to four keys: title, slug, id and tv.NAME for simple fields. Prefix minus for descending. Stable passes use effective raw values, numeric fields as finite f64 (missing first ascending); order=desc reverses the complete result, including ties as before. Tree order is standalone.

## 251 · Group resource rows by TV and render page-local headers

Set group to a scalar TV name and groupTpl to a header chunk. Grouping by raw text is primary, with the selected ordering inside each group. Paging still counts documents; a continued group repeats its header. Rows and headers expose [[+group]] and [[+group_first]] (0/1).

## 252 · Follow resource TV links in both directions within visible scope

``[[Resources? &relation=`related` &direction=`in` &tpl=`Card`]]`` finds visible pages referring to the current document. Default out follows the selected resource TV. No self-links or cross-context targets. Omit parent for context-wide relationships; an explicit parent retains the subtree and depth filter. Builder queries specify a parent.

## 253 · Rank related documents by shared field values

``[[Resources? &similar=`topic,tags` &tpl=`Related`]]`` awards one point for each nonempty equal raw TV, or any shared multiselect option. Choose one to four distinct simple fields. Positive scores only, excluding the current document. [[+score]] is available. Group first, then descending similarity, then normal sort. No parent means current context. This is deterministic matching, not full-text or semantic search.

## 254 · Compose catalog filters and paginated navigation visually

Set paginate=1, radius (neighboring page count, default 3, max 6) and arrows=1 for previous/next links. Pick up to four choice fields and a numeric range to generate Catalog instead of Resources. Only validated catalog inputs are preserved in pager links.

## 255 · Check query workflows and measure uncached public listings

After building, run `python3 tests/queries.py`, `node tests/queries.cjs` and `python3 tests/browser.py --queries` (Firefox with puppeteer-core). The HTTP fixture uses a disposable SQLite installation or an empty disposable TERRA_TEST_DATABASE_URL. It exercises rejection of invalid parents, cycles, mistyped inputs and duplicate similarity keys; checks escaped labels, numeric order, group boundaries, preserved filters and hidden targets; then restarts with a strict schema check and combines inheritance, property sets and typed calls. The browser builds a filtered listing, checks the sandboxed preview and verifies that the temporary row chunk was not saved.

### Local measurement

```sh
cargo build --release --locked -j 4
python3 tests/query_scale.py --output /tmp/queries.json
```

Fresh SQLite site on a shared Linux host: 10,000 synthetic items plus a root and five listing pages. One persistent loopback client. One warm-up followed by 30 timed requests per query in fixed order. Requests carry a page parameter to bypass the shared page cache. Each response is checked against an independently computed 20-row slice, including group headings; the sample cycles over the first five pages. Table in milliseconds, nearest-rank p95.

| Listing | Matching items | Before median | After median | Before p95 | After p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Tree order | 10,000 | 6.01 | 6.13 | 7.55 | 10.70 |
| Numeric TV then descending ID | 10,000 | 13.52 | 7.45 | 15.70 | 8.64 |
| Grouped by topic | 10,000 | 9.24 | 9.12 | 9.85 | 10.52 |
| Two similarity fields | 2,286 | 8.21 | 8.44 | 8.85 | 10.27 |
| Topic and number range, sorted | 610 | 6.37 | 6.47 | 7.03 | 7.48 |

[Before](queries-255-before.json) is the optimized build at stage 254. [After](queries-255.json) caches numeric keys per candidate rather than parsing both operands for every comparison, uses cached text keys and updates the embedded preview controls. Binary SHA-256 values are in the files. Numeric median dropped by about 45%; four other p95 values increased. Two short sequential runs do not establish significance, saturation throughput, production capacity or reference performance. Listings still scan the site and may sort all matches before selecting a page.
