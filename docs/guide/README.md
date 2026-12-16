# Terra CMS user guide

[Terra CMS](../../README.md) · [Русский](README.ru.md)

**First visit?** Ask the site administrator for the site address and your own password. In the examples, add paths such as `/admin` to that address. Use the full editor for the first exercise. On a working site use a test section, not the home page.

## Where to start

| Your task | Instructions |
|---|---|
| Add a page, change the menu, prepare SEO, work in the table | [Editing and publishing](editing.md) |
| Send an article for review, schedule a change, recover text | [Teamwork and revisions](review.md) |
| Move a section, copy part of a tree, restore trash, import CSV | [Bulk changes and exchange](bulk.md) |
| Add photos, blocks, templates, lists, navigation and translations | [Design and media](design.md) |
| Set permissions, configure forms, moderate comments, manage a site | [Administrator guide](admin.md) |
| Register, enter a private area or download a restricted file | [Visitor guide](visitors.md) |
| Install, upgrade, back up or restore Terra | [Operator checklist](operations.md) |
| Deploy with systemd or Compose, monitor, configure retention | [Release candidate](release.md) |
| Fix a problem or report an error | [Troubleshooting](help.md) |

[Develop from the terminal or connect an agent](agents.md)

## Signing in and finding tools

1. Staff open `/admin`. Enter the generated password, not the account name. When required, enter the current authenticator code. Visitors use `/account` instead. The owner of a new local installation uses `storage/admin.key`.
2. Open `/admin?workspace`. The navigation panel lists pages and elements; the editor shows the selected item. **EN / RU** switches the interface, not site content. Some tools and messages still use Russian. Use **Profile** to update your details; an avatar is a public library image.
3. Filter the tree by name or use Ctrl/Cmd+K to search the workspace, including local edits. Type `>` for commands. Alt+1 focuses the tree filter, Alt+2 the active tab and Alt+3 the editor. On a small screen reopen the side panel to switch pages.
4. Pin frequent items in **Favorites**. **Recent** is optional. **Remember** and **My tabs** save and reopen references, not unsaved content. Sign out via **Sign out** after saving. Closing a tab is not logout.

## What changes immediately?

| Action | Result |
|---|---|
| Preview, opening a version for comparison, local typing | No public commit. A private recovery copy may be created. |
| Save page / Save all | Commit one page / the whole working snapshot. Already published content can change immediately. |
| Save a working copy | A shared editorial draft, not the public revision. |
| Confirm a reviewed change / enqueue | Immediate write / job awaiting execution. Check the result before repeating. |
| Change an account, upload a file or replace an image | Separate operation. Closing the workspace or restoring page history does not undo it. |

**Vocabulary:** a resource is a tree item; a document is a resource with its own body. The alias is a URL segment. A template is a page layout, a chunk is a reusable fragment and a TV is a named field with type and display rules. A revision is a committed state. A context is a site branch with its own settings or domain.

[Full feature reference](../features.md) · [Template syntax](../tags.md) · [Technical operations](../operations.md)
