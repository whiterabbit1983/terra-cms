# Site administration

[User guide](README.md) · [Русский](admin.ru.md)

## Give an editor access to one section

1. In the full workspace create a resource group containing the section root under **Policies**. Define a custom role for the group and any required domain contexts. Start with edit permission. Add create, publish, trash or upload only when needed. Do not grant `read_all` for a section-only role. Save the settings before assigning the role.
2. In **Users** create a named account, assign the role and transfer the generated password privately. Never share the owner key. Administrator accounts have broad rights. The built-in editor and viewer roles can read drafts; use custom policies for narrower access.
3. **Branch permissions** can deny read, edit, create, publish or trash down a subtree. A descendant cannot override an inherited denial. **Staff groups** restrict tools across accounts, not the content hierarchy. A personal exception can temporarily lift an individual restriction, not a group restriction. **Visitor groups** control access on the public site and are separate.
4. Check the effective access matrix and inspect the role against one allowed and one unrelated page. Verify using a test account in another browser. Confirm that it can save a draft in the right place and cannot change the other section. A visible button or tree label is not evidence of permission. Inspect does not simulate form locks or all staff restrictions.
5. Under **Forms** choose a role, action (create or edit) and optionally a template. Set labels, tabs, required fields and defaults. Test both actions. A hidden field is not a substitute for an access policy. Configure dashboard widgets and workspace shortcuts separately. When staff leave, suspend access, review active sessions, assignments, substitutes and scheduled work. [Staff rules](../staff.md)

**Important:** editing the text of an already published document can change the live site even without permission to toggle publication. Use [mandatory review](review.md) if this must not happen. Never put secrets in settings, templates, fields or exports.

## Site structure and URLs

- Under **Settings** create a key, enter its value and **Save all**. For example, `tree_max_depth` = `8` limits the distance from home; `tree_max_children` = `500` includes trash. Use `tree_child_document` = `Base` for new children or `tree_child_model_news` = `Article` for the existing model `news`. Set a valid template. Existing pages are not retemplated. Test with a new draft. [All tree rules](../tree-next.md)
- Under **Document types** assign a template and required TVs. Use **Site preferences** for typed controls. A **Branch setting** overrides a public setting at the nearest ancestor; an empty value is an intentional override. Insert `[[++brand]]` to read `brand`. **Categories** organize elements, not the page tree.
- **Contexts**: create or select a first-level root, enter a lower-case domain without scheme or port and configure language and isolation. Coordinate DNS, certificate and allowed hosts with the operator. Disabling a context stops public access but reserves the domain. Test each domain separately.
- **URLs and errors**: map an old exact path without query string to a published destination. Start with a temporary redirect. Choose separate error pages, set the public origin and robots rules for each domain. Check `/robots.txt`, `/sitemap.xml` and the HTTP status of a nonexistent page. Use **Preflight**, **Link check**, **Dependencies** and **Unused elements** before removal. Reports cannot prove absence of dynamic references.

## Members-only section and downloads

1. Under **Visitors** create an account with the group `partners`. Save the generated password once. On the section root require selected groups under visitor access and enter `partners` exactly. Save. Empty rules inherit; `*` permits every signed-in visitor. Within one list any group suffices, but every restricted ancestor must allow access.
2. Test the child URL signed out, signed in without membership and signed in as a member. Expect a login prompt, denial and content respectively. Staff sign-in does not grant visitor access. Before enabling automatic admission, inspect all `*` sections. Moderated applications need an independent identity check.
3. For an attachment open **Private files**, upload a supported file of up to 1,000,000 bytes, specify explicit groups and copy the generated link. The download checks its own groups, not page rules. Recheck with a nonmember. Never use public media or **Files** for confidential content. Revocation cannot recall copies already downloaded.

## Contact form and moderation

1. In **Website forms** (not editor **Forms**) create `contact`, a title and success message. Add required `email` and `message` fields of types email and multiline. Enable intake and save the site. Insert this tag in the destination template or chunk:

```html
[[Form? &name=`contact` &async=`1`]]
```

2. Submit harmless test data. Look for the receipt in **Submissions**, not just in email. Filter by form or unread status. JSON exports one page without attachment bytes. Deleting a form does not delete submissions. Set retention and arrange a prune job with the operator. Never request passwords. A form is public by default even if the embedding page is private.
3. Optional steps run in order: `trim,verified,notice,audit,email`. Select the needed subset. The verified step requires a signed-in visitor with a confirmed recovery address, not proof of the address typed in the form. Email needs operator configuration. Conditions can depend on a preceding unconditional choice or checkbox. Treat uploaded files as untrusted. [Details](../community.md)
4. For comments place `[[Comments]]` directly in the stored HTML document template, not a chunk. Sign in as a visitor and submit a test comment. In **Comments** publish or delete it. The public comment shows the visitor name. Removing the tag does not erase the discussion.

## Routine checks

Check **Dashboard**, **Errors**, **Jobs** and **Journal**. Search by resource ID or revision. Inspect the cause before retrying deliveries: recipients may already have received them. Cache clearing is not a rollback. Use **Extensions** only for reviewed, trusted packages; inspect permissions, dependencies and versions before enabling or rolling back. Test configuration imports separately. See [extensions](../extensions.md) and [operating procedures](operations.md).
