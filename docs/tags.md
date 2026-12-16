# Template tags

Tags are expanded in templates and chunks. Values are not reinterpreted as template code.

| Example | Meaning |
| --- | --- |
| `[[*id]]`, `[[*pagetitle]]`, `[[*url]]`, `[[*lang]]` | Document attributes |
| `[[*heading]]` | Custom field, falling back to the page title |
| `[[*price]]` | Page field or template variable |
| `[[*content]]` | Sanitized formatted body |
| `[[++site_name]]` | Nearest branch setting, falling back to the site setting |
| `[[~2]]` | Address of a published resource |
| `[[Account]]` | Link to visitor sign-in and sign-out at /account |
| `[[Menu]]`, `[[Languages]]` | Links in the current context or translation group |
| `[[$Header]]` | Reusable chunk, up to 12 nesting levels |
| `[[@Stamp]]` | Installed extension snippet |

## Resource properties

- `[[*longtitle]]`, `[[*description]]`, `[[*introtext]]`, `[[*menutitle]]` expose optional resource text on the page. Existing fields of the same name win. The resource description and SEO meta description are independent.
- In a nested Menu item, `[[+title]]` uses the menu label with page title fallback; `[[+pagetitle]]` always uses the original title.
- Add `` &isfolder=`1` `` to Resources or Catalog for explicit logical folders, or use 0 for other items. The row value is `[[+isfolder]]`. This is a label, not a child count.

## SEO

Use `[[Seo]]` once in the HTML head instead of a separate title. It emits escaped search and social metadata configured on the requested page. Optional structured data is serialized as JSON-LD with markup delimiters encoded. See [field options and report boundaries](seo.md).

## Layouts, formatting and queries

[Worked catalog example](queries.md#worked-catalog-example) · [Local listing measurements](queries.md#local-measurement)

See [formatting, inheritance and the visual query builder](queries.md) for UTC dates, exact decimal display, excerpts, compound If, Extends and Slot, typed Params, reusable Properties, multiple sort keys, grouping, references, similarity and pager controls. A field in a generated row is a parameter (`[[+tv_price]]`), not the current page field (`[[*price]]`).

## Resource lists

```
[[Resources? &parent=`1` &depth=`2` &tpl=`Card` &sort=`title` &order=`desc` &limit=`12` &include=`price,badge`]]
```

Card: `<a href="[[+url]]">[[+title]]</a> [[+tv_price]]`. Available: id, parent, title, url, idx, slug, active and up to 16 selected TVs prefixed with `tv_`. Parent defaults to the current resource, depth 1 (max 32), limit 10 (max 100). Sort by tree (stored order), id or title; offset skips results. Filter by `template` or use `field` and `equals` together for exact TV matches before display formatting. The equals argument accepts nested scalar tags. Only visible resources of the current context participate.

## Nested menus

```
[[Menu? &parent=`1` &depth=`3` &tpl=`NavLink` &activeTpl=`CurrentLink`]]
```

Plain `[[Menu]]` remains flat. With arguments Terra wraps items in nested ul/li and defaults to accessible links with aria-current. Supply chunks for the inside of each li, e.g. `<a href="[[+url]]">[[+title]]</a>`. In addition to resource list fields, level starts at 1 and children indicates displayed descendants. The parent defaults to the current context root. Hidden menu branches are skipped.

## Breadcrumbs and pagination

`[[Breadcrumbs]]` runs from the visible context root to the current page. Optionally select a chunk with `&tpl`. `[[Resources? &parent=`1` &limit=`10` &paginate=`1` &tpl=`Card`]]` adds numbered navigation. The `page` query parameter starts at 1 and is clamped to available results. All paginated lists on a page use the same parameter.

## Public search

`[[Search]]` renders a GET form (`q`) and escaped results. `[[Search? &tpl=`Hit` &limit=`10`]]` adds a custom result chunk. Use `[[+url]]`, `[[+title]]` and `[[+excerpt]]` for the first 200 characters. All words must match. Titles carry more weight. Up to eight terms and 128 characters; limit defaults to 20, maximum 50. Only documents in the current context participate; noindex, files, mirrors and redirects are excluded. Search matches titles and Markdown text, not the rendered template. It can skip candidates with a conservative substring mask, then checks exact matches and visibility. The warm worker can [checkpoint masks](tree-next.md) for restart.

## Public form builder

```
[[Form? &name=`contact`]]
```

In **Формы сайта** set a key, title, success message and up to 16 text, email, phone, checkbox, multiline, select, date, time or numeric fields. See [conditional fields, attachments and handlers](community.md). Enable intake explicitly, apply and save the site. Public forms are global even when embedded on restricted pages. Never request passwords or confidential data. Rendered forms bypass shared caching. Native POST checks the schema digest, required values, field formats and a unique receipt before storing a record. Intake limits per minute: 5 per session and 60 overall; up to 10,000 retained across all forms. Definitions and submissions are separate; deleting a form does not erase its records. Protect backups and plan retention.

## Asynchronous intake

```
[[Form? &name=`contact` &async=`1`]]
```

A small inline script submits the same form using fetch. If scripts are blocked, native POST still works. A successful response clears fields and keeps the button disabled for this receipt. On transport errors, retry with the same receipt to prevent duplicate records. The client never inserts returned markup. Request `Accept: application/json` for a 201 JSON confirmation.

## Collection views

```
[[Rows? &field=`cards` &tpl=`Card` &where=`available` &equals=`1` &sort=`price` &numeric=`1` &order=`desc` &offset=`0` &limit=`6`]]
```

Exact matches are filtered before stable sorting and slicing. Numeric mode treats unparseable values as zero. `idx` stays the original one-based position. In the editor, search affects visibility only. Export includes all rows; import appends an array of objects with string values and known keys, subject to normal validation on save.

## Page blocks

```
[[Blocks? &field=`story`]]
```

Create a blocks TV called story. Use the block palette in the page editor. The inline text preview uses manager styles; use full preview for site styling. Each heading, paragraph or quote stores `type` and `text`. An image stores `type`, `photo` and `alt`. The renderer escapes text and supports line breaks without evaluating tags. The same row exchange, size and count limits apply as for repeaters.

## Custom block sections

Create an `Offer` chunk (`<section>[[+title]] · [[+cost]]</section>`). In a blocks TV’s options enter `Offer=title,cost:number|Banner=body:textarea,photo:image` after creating both named chunks. Each entry adds a palette button. Built-in blocks still work. Up to 24 types with 16 optional fields each. Field types match repeaters. Only the configured chunks are dispatched; values remain escaped data.

## Responsive image blocks

An image entry in a blocks TV may include `"widths":"480,960,1200"` when those exact candidates exist. Choose the responsive option on a library image to populate this from its measured widths. The renderer emits a WebP source with `sizes="100vw"` plus the original image as fallback. Omitting widths preserves ordinary figure output. Cross-site transfers still need the referenced files.

## Nested column layouts

Choose **+ 2 колонки** or **+ 3 колонки** in a blocks TV. Expand each column to edit its independent list. `[[Blocks]]` renders a responsive grid. The `columns` record has `left`, `right` and optional `third` keys containing serialized block lists. Columns are ordered left to right. Override `.terra-columns` in your template if needed.

## Translation workspace

Administrators open **Переводы** on a page. Link an unassigned resource, detach a member or create a draft document under a parent with a different effective language. Review copied fields, references and inherited access before publishing. Save the whole site. `[[Languages]]` lists visible siblings. Put `[[Alternates]]` in the head for the first visible indexable URL per language. Configure crawler origins for absolute URLs. Links from other domains to an unconfigured main origin are omitted rather than pointing to the wrong host.

## Indexed word search

```
[[Search? &mode=`stem` &tpl=`Hit`]]
```

The first query builds a shared, immutable index of document titles and Markdown text for the current site revision. The index includes unpublished and restricted documents internally, but every result is checked against the current context, visible URL set and indexing policy before output. Commits reuse unchanged indexes and retokenize only changed documents for small updates. Changes affecting more than 256 searchable documents trigger a lazy rebuild. Russian and English Snowball stemming approximates inflections; it is not dictionary lemmatization. All tokens must match. Plain `[[Search]]` retains substring matching.

## Catalog filter builder

```
[[Catalog? &parent=`2` &tpl=`Card` &filters=`region,kind,price` &include=`price` &paginate=`1`]]
```

Generate the tag in **Фильтры каталога**. Use up to four select, multiselect or radio TVs and one number TV. Each choice tests exact membership, numeric bounds are inclusive. Conditions combine with AND. Query parameters `f1` to `f4` follow choice order; `min` and `max` are numeric. Unknown choices and invalid bounds are ignored. Use one filter form per page. Resource scope and chunk rules are the same as for Resources.

## Moderated comments

Insert the literal `[[Comments]]` directly into a stored HTML document template, not via a chunk or deployment file. Visitors must sign in and have access to the page. Approved comments show the visitor account name and escaped text. Managers can approve or erase messages under **Комментарии**. The latest 50 approved messages are shown, without shared caching. Three submissions per visitor per minute, 2,000 characters each, 20,000 retained site-wide. Purging a page removes its thread. Removing the tag or deleting a visitor does not erase their submissions.

## Fragment caching

```
[[Cache? &chunk=`Summary`]] [[!*title]]
```

A literal named chunk renders without caller parameters. The cache key includes the page, revision, render depth and package generation. An evaluated `!` tag inside, a comment section or an active public form prevents storage of that fragment. Non-cacheable neighboring tags still prevent whole-page caching. Cache hits preserve tag and call budgets. Manual and scheduled cache clears purge both caches. `fragment_hits` in the administrator dashboard response counts reuse.

## Translation keys

Use `[[%nav.home]]` for a dictionary entry. With `welcome` set to `Hello {name}`, use:

```text
[[%welcome? &name=`[[*title]]`]]
[[%nav.missing:default=`Home`]]
```

Lookups use the current context language, its less specific forms and finally `ru`. Substitution is single-pass and escaped. Parameter values do not execute as tags.

## Repeating fields

Create a repeater TV named `cards` with options `title|price:number|photo:image`. Add this to the template:

```text
[[Rows? &field=`cards` &tpl=`Card`]]
```

Create a chunk named `Card`:

```html
<article><h3>[[+idx]]. [[+title]]</h3><span>[[+price]]</span></article>
```

Each row gets a one-based `idx`. Values are escaped and are not evaluated as tags. Empty lists render nothing. Rows share the page's rendering budget.

## Gallery

Create a gallery TV called `photos`. Use ``[[Rows? &field=`photos` &tpl=`Photo`]]`` in the template. The `Photo` chunk can link a thumbnail to its public original:

```html
<figure><a href="[[+photo]]"><img loading="lazy" src="[[+thumb]]" alt="[[+alt]]"></a><figcaption>[[+caption]]</figcaption></figure>
```

## Arguments

Pass literal arguments to chunks and extensions:

```text
[[$Card? &label=`New` &category=`Books`]]
[[@Stamp? &label=`New`]]
```

In Card, use `[[+label:upper]]` and `[[+category]]`. Extension snippets receive their arguments as a separate object. Chunk and extension arguments can interpolate scalar fields, settings, links and parameters, including modifiers. Only template-authored tokens are expanded. Substituted data cannot introduce new tags or arguments.

```text
[[$Card? &label=`[[*heading:upper]]` &path=`[[~2]]`]]
[[If? &value=`[[*featured]]` &is=`1` &then=`Featured` &else=`Normal`]]
[[Each? &field=`topics` &tpl=`Topic`]]
```

If chooses a literal chunk name. Without `is`, empty strings and `0` are false. The else branch is optional. Each splits a field at pipes and renders nonempty items with `[[+idx]]` and `[[+value]]`. An If inside an iteration retains the current parameters. Loops consume the shared 4096-tag budget.

```text
[[*subtitle:trim:default=`Untitled`]]
[[*category:eq=`news`:then=`Updates`:else=`Archive`]]
[[*heading:replace=`Old==New`:limit=`40`]]
[[++site_name:upper:append=`!`]]
```

Scalar modifiers: upper, lowercase, trim, length, limit, default, empty, notempty, prepend, append, replace, eq, ne, contains, then, else. Scalar output is escaped once. Escaping does not make arbitrary values safe in executable code or URLs. An evaluated tag prefixed with ! (for example `[[!Greeting]]`) prevents caching the whole rendered page, including when used inside a chunk.

Existing inline Rhai snippets and final-page plugins remain supported for older snapshots. A snippet such as `[[Greeting]]` returns text; a plugin receives and returns html. Their variables include title, lang, url and id. Use [packages](extensions.md) for new extensions.
