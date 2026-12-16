# Editing and publishing

[User guide](README.md) · [Русский](editing.ru.md)

## Exercise: publish an announcement

Use a test installation with the demo content and a role allowed to create and publish. Goal: a public page at `/open-day`. If a button is missing, see [access and errors](help.md) rather than changing another page.

1. In `/admin?workspace` select the home page under **Pages**. Choose **New page** or right-click the saved parent and create a child. Do not edit the parent's title. A new page has its own ID.
2. Enter **Open day**, choose template `Base` and check the parent. Replace the suggested URL alias with `open-day`. Enter the segment only, without slashes. Use Latin letters, digits, hyphens and underscores. Top-level `admin`, `account`, `media` and `files` are reserved. A trashed page may still occupy a path.
3. In source mode add the text below. It uses Markdown: a heading, emphasis and a link to the demo About page. Verify the destination on your installation.

```markdown
## Programme

**10:00** — Guided tour.

[About](/about)
```

4. Keep **Published** off. Preview the page, then **Save page**. Note the reported site version. Reopen the page by ID. The draft must be available to the editor but not to a signed-out visitor. Preview is not proof of public availability.
5. Check the template, required fields and visitor access. Enable **Published** and optionally **Show in menu**, leave both dates empty, then save. Visit `/open-day` in a private window. Check the title, link and mobile layout. If review is mandatory, ask a publisher to handle initial publication.
6. To withdraw without losing the URL, uncheck **Published** and save. This can hide children too. For a live page that must stay online during editing, use a [working copy](review.md).

## Text, fields and preview

- **Visual editor**: select text to add a heading, list, quote or link. Place the caret before inserting a library image. Visual editing stores HTML, not the original Markdown. Copy the original source first if formatting matters. Check the sanitized preview.
- **Edit on canvas**: edit supported text or fields in the rendered page, then transfer them **to the editor** and save normally. Cancelling the canvas does not publish. Template tags belong in templates and chunks, not the body.
- A template change can change the set of fields. A model may require a particular template and nonempty fields to publish. Clearing a TV to an empty string is different from resetting it to **Inherit** or **Auto**. Check inherited values after moving a page. See [field examples](design.md).

## Resource types

| Type | How to use it |
|---|---|
| Document | Own body, template and fields. Use for an article. |
| Web link | Enter an ID or full HTTP(S) URL. Test with 302 or 307 before making the redirect permanent with 301 or 308. Preview shows status and destination. |
| Mirror | Select a source and either its presentation or a local title, template and fields. The body remains linked. Check access to both pages. |
| From file | Choose an available text file in a configured source. Changes to the file are separate from document history. |

## Publication, menus and SEO

- Set publication start and end in browser-local time. The end must be after the start. Check the published flag, ancestors and context as well. A window controls visibility, not which revision is served. To replace content at a specific time, schedule an approved working copy.
- Give the menu a short label and add a long heading, introduction, SEO title, description and social image where available. Check the search preview. Menu, list, internal search, robots and sitemap controls are distinct. None protects a private document.
- Before a rename, record the old URL and check incoming references. A parent rename changes descendant paths. Automatic 301s are off by default. Ask an administrator to map retired paths under **URLs and errors**, then check the old and new addresses. [SEO details](../seo.md)

## Large sites

In `/admin?tree` expand a branch or search for `#2`. Choose **Quick edit** for the title and, for documents, body. **Open in editor** downloads the whole workspace. In `/admin?table` set parent, template, status, menu, field or query filters and press **Show**. Enable body search only when needed. Use either sort key and store a frequent filter in one of 5 slots. A saved view stores the query, not fixed results.

Open a row. **Save document**, **Save TV** and **Save SEO** are separate writes. Confirm the result of each before closing. A preview is not a save. **Incoming links** helps find potential dependencies; it cannot detect every dynamic reference. For multiple rows see [bulk changes](bulk.md).
