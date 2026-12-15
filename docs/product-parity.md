# Product parity: acceptance scenarios

The reference is the workflow in MODX Revolution, not its storage layout. A feature counts when a person can complete the task in the manager and see the expected result on the site. Matching table names, package formats and implementation details are not acceptance criteria. This is a working checklist, not a certification of full parity.

## Resource scenarios

| User goal | Acceptance check | Current boundary |
| --- | --- | --- |
| Publish a document | Create a child, edit text, preview it, publish and visit its nested address. | Saving commits the full site snapshot. |
| Redirect visitors | Select **Ссылка**, enter a page ID and publish. Move the target; the redirect follows it. Preview shows the destination without navigating. | Temporary redirect; external destinations must use HTTP or HTTPS. |
| Reuse one article in another section | Select **Зеркало**, choose a source, publish, then change the original. The second URL shows the updated original without redirecting. | Source body, fields and template; mirror URL and navigation context. Mirrors cannot point at redirects. |
| Remove a linked source | Unpublish the source or a parent. Internal redirects and mirrors return not found. Republish to restore the references. | Resolve references before permanently removing the target. |
| Publish from a file | Choose **Из файла**, select a public text file, and publish. Replace the file without saving the page; the next visit shows the change. | Public text sources only. A missing file returns not found. The file itself does not become private. |
| Migrate a section | Convert a sample export, load the snapshot and verify each resource type by visiting its URL. | Unsupported targets become unpublished drafts for review. Test representative real content before switching over. |

Reproduce the public behavior checks with [the HTTP suite](operations.md#verification). The migration fixture is synthetic. Browser checks and side-by-side comparison with an existing site are separate from that suite.

## Remaining product gaps to verify or implement

- **Editing:** save one resource without committing unrelated edits; resolve concurrent changes per resource; bulk move, publish, unpublish and restore selected branches.
- **Manager customization:** give different editorial teams tailored forms, hidden fields and default values. Organize elements in categories and search across resources and elements.
- **Access:** restrict a public section to signed-in visitors and verify inherited access to descendants. Manager editing restrictions alone do not provide this.
- **Media:** organize folders in a writable remote source and apply source-specific user permissions. The external source currently supports browsing only.
- **Extensions:** discover and update packages from a catalog, check dependencies, and roll back an update from the manager. Local package installation does not cover this workflow.
- **Operations:** give administrators a searchable audit trail of who changed resources, permissions, packages and files, beyond the 50 stored site revisions.
