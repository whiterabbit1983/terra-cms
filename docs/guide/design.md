# Layouts, fields, media and translations

[User guide](README.md) · [Русский](design.ru.md)

## Add a picture safely

1. Open **Media library** and select a folder. Drop or select up to 100 images, at most 1,000,000 bytes each. Check individual results. Stop cancels pending uploads only. A successful upload is public immediately, even before you save a page. For restricted material use [private downloads](admin.md).
2. Add tags, caption, credit and a useful description of the image. Default alt text applies to subsequent inserts, not existing pages. Put the caret in the body, insert the image, check its alt text and preview on a phone. A folder move keeps the media URL.
3. For a different framing on one page, crop, rotate or mirror a **copy**, then replace the reference on just that page. For reusable sizes, set a focal point and choose crop presets. For responsive blocks choose only available widths.
4. To change all uses, an administrator checks possible uses and duplicates, backs up, chooses **Replace file** in the same format, reviews the comparison and confirms. The address stays the same and derivatives are rebuilt. Check external caches. Use the original's archive for a previous version if retained; site history does not restore files. [Media details](../media.md)

## Exercise: build a page from blocks

On a test site, use an administrator account. Do not edit the template shared by live pages for this exercise.

1. In **Templates** create `Story`. Use the following source. The SEO tag replaces a separate title element. Save the template before assigning it.

```html
<!doctype html>
<html lang="[[*lang]]">
<head><meta charset="utf-8">[[Seo]]</head>
<body>
  <nav>[[Menu]]</nav>
  <main>
    <h1>[[*pagetitle]]</h1>
    [[*content]]
    [[Blocks? &field=`story`]]
  </main>
</body>
</html>
```

2. Under **TV fields**, define `story` with type **Blocks** and template `Story`. Apply and **Save all**. Create a draft using this template. If the field is missing check its spelling, template binding and role form.
3. Add a heading, paragraph, quote or image. Drag a heading within the same list or use arrows. Sections and containers group rows. Columns hold separate lists. Set padding, alignment, width, background and device visibility. Maximum 2 layout levels and 100 total rows per field after expansion. Hiding on mobile is not access control.
4. Preview in the page layout, then save the page. In the server table use **Fields with blocks**, choose `story`, preview and **Save TV**. Document text and SEO have separate save controls.

### A copy or a shared set?

An administrator can mark rows in one list, **Save selected** under a name, then **Save all**. In the section library, insert a copy for independent editing. Choose **Link** at the top level only if every linked placement should follow future changes. Detach with **Replace with copy** before making an exception. Never put private information in the shared library.

To edit an existing set centrally, save pending table edits, open the relevant block field and choose **Edit shared set**. Review the number of direct references and confirm. Check every affected layout: a valid set can overflow the row limit when combined with local blocks. This confirmation can change live pages.

## Reusable data and lists

- Create a **chunk** `Header` and insert `[[$Header]]` in a template. A change affects every caller. In the source editor use Ctrl+Space for tag completion. Review **Dependencies** before renaming a source. For file-backed elements, save the file separately; a site snapshot preserves the binding, not its contents.
- For a price, define a numeric TV `price` and insert `[[*price]]`. Dates use `YYYY-MM-DD`, time `HH:MM`, checkboxes `1` or `0`. A resource TV stores an ID and can render a visible URL. A local empty value overrides inheritance. Reset to use the nearest compatible visible parent or fallback.
- For repeated cards define a repeater TV `cards` with options `title|price:number`. Add a chunk `Card` containing the first line below. Put the second line in the template. Add rows on the page and preview. For a gallery use a gallery TV, a row chunk with `[[+photo]]`, `[[+thumb]]` and `[[+alt]]`, and the same Rows pattern.

```html
<article><h2>[[+title]]</h2><p>[[+price]]</p></article>
[[Rows? &field=`cards` &tpl=`Card`]]
```

Use `[[Breadcrumbs]]` for the path, `[[Menu]]` for navigation, `[[Search]]` for site search and `[[~2]]` for a link to a visible resource. Use **Catalog filters** to build a product query. See [layout slots, parameters and filters](../queries.md) and [the tag reference](../tags.md) for Resources, Catalog, conditions, settings, dictionaries and caching.

## Languages and themes

Create a language branch, set its language and link translated documents in a translation group. Translate the draft manually, check aliases and publish each language. Use `[[Languages]]` for switching. Define `nav.home` under **Dictionaries** and render `[[%nav.home]]`. For `en-gb` the fallback is `en`, then `ru`. Changing the manager language does not translate content.

Under **Extensions → Website themes** install Folio, Orbit or Grove, preview on a saved document and review the exact target pages. Installing alone does not switch existing pages; confirming activation does. Review local edits and dependencies before a component update or removal. [Component exchange](../components.md)
