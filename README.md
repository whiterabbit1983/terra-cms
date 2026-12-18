# Terra CMS

[Immutable Linux, Windows and macOS preview: build, isolation and deployment](docs/immutable.md) · [Runtime evidence and open checks](docs/runtime-acceptance.md)

[Russian](README.ru.md) · [User guide](docs/guide/README.md) · [Feature reference](docs/features.md) · [Readiness audit](docs/readiness.md)

Terra is a Rust CMS for sites organized as a tree of pages. Editors can prepare a new version while the current one stays online. Administrators manage templates, access, media and the review process. Terra uses SQLite by default and also supports PostgreSQL.

The [migration tool](docs/migration.md) does not automatically transfer extensions or access policies. See [scenario coverage](docs/product-parity.md) and [the latest replay](docs/review-375.md).

**Terra CMS 1.2.0-beta.1 · Immutable Runtime.** [Try four sites locally](docs/testing.md) · [Manual test checklist](docs/checklist.md) · [Install the binary or container](docs/guide/release.md) · [RC acceptance record](docs/acceptance.md) · [Change log](CHANGELOG.md) · [Security](SECURITY.md)

## Develop with an agent

The server, CLI, MCP and preview ship in one Rust executable. A prebuilt binary needs neither Python, Node.js nor Cargo. [Guide](docs/guide/agents.md).

```sh
cargo build --release --locked
export PATH="$PWD:$PATH"
terra new ../my-site --starter business
cd ../my-site
terra dev
```

## Run locally

Use Linux or macOS with Git, Rust 1.99+, Cargo, a C compiler, OpenSSL and a POSIX shell. The first build can take several minutes. No Node.js installation is needed to run the CMS.

```sh
git clone https://github.com/whiterabbit1983/terra-cms.git
cd terra-cms
./start.sh
```

1. Open the [demo site](http://127.0.0.1:8000/) and [manager](http://127.0.0.1:8000/admin). Use the generated owner password in `storage/admin.key`. Keep this file and `.env` private. Give staff individual accounts, not the owner key.
2. Stop the server with Ctrl+C. Restarting with `./start.sh` preserves data. An empty database is seeded from `storage/site.json`, initially copied from `demo.json`. Editing the seed does not change an existing site.
3. The default database is `storage/terra.sqlite`. For PostgreSQL set `TERRA_DATABASE_URL` before starting. Changing the connection does not move your data. See [installation and upgrades](docs/operations.md#local-setup).

## Choose a workspace

| Address | Use it for |
|---|---|
| `/admin?workspace` | Full editor: tree, templates, blocks, review, site tools. Downloads the site snapshot. |
| `/admin?tree` | Paged tree, title or ID search and quick edits. Default at `/admin` above 250 resources. |
| `/admin?table` | Server filters, individual text, field and SEO saves, trash and job status. |
| `/admin?elements` | Edit one stored element without loading the complete site. |
| `/account` | Visitor sign-in, profile and sessions. Separate from staff access. |

## Publish your first page

1. In the full editor, select a published parent under **Pages** and choose **New page**. Enter a title, an unused alias such as `news`, a template and content.
2. Check **Preview**. Leave **Published** off and choose **Save page** (Ctrl/Cmd+S) for a draft. **Save all** also commits templates, settings, page order and other pending edits. Save a new parent and template before dependent pages.
3. When ready, publish and save. Check the URL in a private window. Direct saves on a published page can go live immediately. Use a **working copy** for review. The menu flag is not an access rule.

A template controls page layout; a chunk is a reusable fragment. Try this in a test template, not in the page body. [Tag reference](docs/tags.md)

```html
<!doctype html>
<html lang="[[*lang]]">
<head><meta charset="utf-8"><title>[[*pagetitle]]</title></head>
<body>
  <nav>[[Menu]]</nav>
  <main><h1>[[*heading]]</h1>[[*content]]</main>
</body>
</html>
```

## Configure the tree

Optional global settings, not branch overrides. Existing content must satisfy the limits. Template names and parent models must exist. Without a mapping the new child inherits the parent's template.

| Example | Effect |
|---|---|
| `tree_max_depth=8` | Limit depth to 8 edges from home. |
| `tree_max_children=500` | Allow 500 direct children per parent, including trash. |
| `tree_child_document=Base` | Default template for children of ordinary documents. |
| `tree_child_model_news=Article` | Higher-priority default for parents with the `news` model. |

Right-click a saved page for available actions. Reviewed grid copies, restores and purges affecting 257–1024 records require the queue. Size limits still apply. Stay signed in and check the job result in the server table. [Tree rules and checkpoints](docs/tree-next.md)

## Documentation by task

[Developer and agent toolkit](docs/guide/agents.md) · `./terra commands --json` · `./terra mcp serve`

- [Editing and publishing](docs/guide/editing.md) · [Review and recovery](docs/guide/review.md) · [Bulk changes and imports](docs/guide/bulk.md)
- [Design, fields and media](docs/guide/design.md) · [Site administration](docs/guide/admin.md) · [Visitor accounts](docs/guide/visitors.md) · [Troubleshooting](docs/guide/help.md)
- [Server table](docs/table.md) · [Resource grid](docs/grid.md) · [Media](docs/media.md) · [SEO](docs/seo.md) · [Staff](docs/staff.md) · [Community](docs/community.md)
- [Themes and components](docs/components.md) · [Queries](docs/queries.md) · [Extensions](docs/extensions.md) · [Architecture](docs/architecture.md) · [Scaling](docs/scaling.md)
- Examples: [walks](docs/walks.md), [pottery studio](docs/studio.md), [sketch club](docs/community.md#300--sketch-club). Use a separate empty installation.

## Before deployment

Do not expose the development server or project directory directly. Use HTTPS, restrict accepted hosts, protect credentials and run **one writer per database**. Additional [public replicas](docs/operations.md#public-page-replicas) serve anonymous traffic only. Verify `/account/ready` on each node. A healthy response is HTTP 204.

Public files stay public even on restricted pages. Use **Private files** for group-only downloads. Site history keeps 50 revisions; it does not replace a backup of the database, files and configuration. Rehearse [offline recovery](docs/operations.md#offline-backups) before upgrading. [Operations guide](docs/operations.md) · [Release checklist](docs/guide/operations.md)

## Verify a development checkout

Run with a clean test environment. Never point `TERRA_TEST_DATABASE_URL` at a working database. The HTTP test needs Python 3 and `requests`.

```sh
rustup target add wasm32-unknown-unknown
bash extensions/build.sh stamp
cargo build --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python3 tests/smoke.py
python3 tests/docs.py
```
