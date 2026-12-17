# Editorial workflow rehearsal

## Reproduce

Run from the repository root with Python 3, Requests and Node. Leave
TERRA_TEST_DATABASE_URL unset for isolated SQLite tests. To test PostgreSQL,
give **each** of editorial.py and content.py a different empty disposable
database. They create accounts and modify content. Never point them at a
working installation.

```sh
cargo build --locked
python3 tests/editorial.py
python3 tests/content.py
node tests/content.cjs
```

The optional UI test uses Firefox at /usr/bin/firefox. Install Puppeteer Core
outside the repository and point NODE_PATH at its node_modules, for example:

```sh
deps=$(mktemp -d)
npm install --prefix "$deps" puppeteer-core@26.1.0
NODE_PATH="$deps/node_modules" python3 tests/browser.py
```

The Python launcher starts a temporary installation on a random loopback port,
uses a fresh owner key and removes the installation afterwards.

## Evidence

- **Two browser sessions.** A journalist creates a separate working copy and
  submits it. The journalist cannot approve it. The public home page still
  serves the original text. The owner approves and publishes. The editor
  refreshes its site data, and an anonymous read shows the new text. The
  same test opens preflight, calendar, dependency, link, inventory and CSV
  panels. This checks panel initialization, not every control.
- **Competing saves.** Owner and editor submit different bodies based on one
  draft token. One succeeds and one receives 409. The test reads the winning
  body, not just the status codes. A viewer cannot read the working copy.
- **Scheduling.** The HTTP scenario cancels a date, schedules again, restarts
  the writer, verifies the new public body and checks that a later conflicting
  page change blocks a queued replacement. It then prepares historical text,
  obtains another account's approval and restores it on a timer without
  changing the visibility window.
- **Other tools.** HTTP cases cover invalid TV batches, local override removal,
  missing media IDs, image variants and descriptions, anonymous routes and
  non-persisting preflight. Node fixtures cover multiline CSV, quotes, stale
  versions, duplicates, traversal cycles and cross-domain route warnings.

## Boundaries

Working copies are shared by scoped editors. They cover title and body, not
every field of a resource. Authors and approvers are compared by account name,
not by verified human identity. Direct saves remain possible under ordinary
permissions; do not treat optional review as mandatory separation of duties.
The owner schedules approved copies. The background check is not a real-time
deadline guarantee. Restoring a database can restore pending jobs too.

Static checks cannot infer every dynamic dependency. Test generated navigation,
authenticated routes, deployment files and extension output separately. This
is a Terra rehearsal, not a fresh reference comparison or capacity measurement.
