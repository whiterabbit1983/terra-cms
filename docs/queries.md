# Formatting, reusable templates and resource queries

Use these features in authored templates and chunks. Values are data, not a way to inject template code. Scalar output is HTML-escaped. See [the tag reference](tags.md) for existing syntax.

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

``&sort=`tv.price,-title,id``` accepts up to four keys: title, slug, id and tv.NAME for simple fields. Prefix minus for descending. Stable passes use effective raw values, numeric fields as finite f64 (missing first ascending); order=desc reverses the complete result, including ties as before. Tree order is standalone.

## 251 · Group resource rows by TV and render page-local headers

Set group to a scalar TV name and groupTpl to a header chunk. Grouping by raw text is primary, with the selected ordering inside each group. Paging still counts documents; a continued group repeats its header. Rows and headers expose [[+group]] and [[+group_first]] (0/1).

## 252 · Follow resource TV links in both directions within visible scope

``[[Resources? &relation=`related` &direction=`in` &tpl=`Card`]]`` finds visible pages referring to the current document. Default out follows the selected resource TV. No self-links or cross-context targets. Omit parent for context-wide relationships; an explicit parent retains the subtree and depth filter. Builder queries specify a parent.

## 253 · Rank related documents by shared field values

``[[Resources? &similar=`topic,tags` &tpl=`Related`]]`` awards one point for each nonempty equal raw TV, or any shared multiselect option. Choose one to four distinct simple fields. Positive scores only, excluding the current document. [[+score]] is available. Group first, then descending similarity, then normal sort. No parent means current context. This is deterministic matching, not full-text or semantic search.

## 254 · Compose catalog filters and paginated navigation visually

Set paginate=1, radius (neighboring page count, default 3, max 6) and arrows=1 for previous/next links. Pick up to four choice fields and a numeric range to generate Catalog instead of Resources. Only validated catalog inputs are preserved in pager links.

<!-- next -->
