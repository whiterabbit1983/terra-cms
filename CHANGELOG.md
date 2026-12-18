# Terra CMS release notes

## 1.2.0-beta.1 — Immutable Runtime evaluation

- [Try the beta](docs/testing.md) · [Проверить бета-версию](docs/testing.ru.md). This is an evaluation build, not a production certification. The original mutable writer is still available; a signed site has no switch back to Development.
- Editable format 2 projects, separate loopback editor, live preview, configurable agent integrations and conflict review. Twelve starters include a shop, news portal and invitation-only photo club.
- Signed Strict and Operator applications for Linux, Windows and macOS. Optional Linux native compilation embeds static bytes and specializes model validation. The normal packaged builder works without a compiler.
- Operator stores requests, records, inventory, orders, accounts and moderation data in separate SQLite or PostgreSQL state. Provider integrations remain opt-in. Test them with authorized sandbox accounts only.
- Operator schema: baseline plus 11 migrations. Review compatibility and rehearse a restore before updating. An application rollback does not roll back data. Use a new isolated database for the trial, never a classic writer database.
- Linux managed rollout, recovery journal, backup checks and systemd units. Windows and macOS service registration is experimental and requires host permissions prepared by an administrator. See [runtime scope](docs/immutable-scope.md).

## 1.1.0-alpha.1 — native toolkit preview

- The writer, CLI, MCP server, offline maintenance and development preview are now one Rust executable. The native package provides both names, `terra` and `terra-cms`. Python remains only in the repository's tests and reference implementations. No new database migration since 1.0.0.
- Retains the 328 previous CLI contracts and adds 17 commands. See [getting started](docs/guide/agents.md) / [быстрый старт](docs/guide/agents.ru.md). For maintenance, run `terra doctor` locally and `terra doctor --json` for remote readiness. Use `terra schema plan` for the database and `terra schema plan --json` to inspect the site-plan command.
- Nine starter options, offline editing and validation, loopback-only browser reload and verified seed transfer into fresh installations. A local preview is not a production writer. Site seeds do not replace backups or carry file stores. For existing sites use pull, review and apply.
- MCP client configuration generators provide project files or manual import fragments. No external AI applications, model subscriptions or credentials are bundled. Never run untrusted project executables.
- SQLite workflows are self-contained. PostgreSQL bundle operations still use the matching PostgreSQL utilities. Import from legacy tables uses an offline JSON export rather than a live MySQL connection. Browser editor assets remain embedded. OS-specific binaries require separate builds; the manual native workflow does not publish releases.

## 1.0.0

- Includes the editor, rendering, deployment and operational changes listed under the first release candidate below.
- Adds the optional [Developer and Agent Toolkit preview](docs/guide/agents.md): `terra` CLI, file-based site editing, signed plans, expiring non-admin credentials and a read-only-by-default MCP server. Requires Python 3.11+ and Requests. The core server does not require the toolkit.
- Upgrade from 1.0.0-rc.1: stop the writer, verify an offline backup, then run `terra-cms schema plan`, `terra-cms schema apply` and `terra-cms schema check`. The new `agent-expiry` step creates `agent_expiry`. Existing accounts are not automatically converted to expiring agents. Roll back only to a separate restored copy.
- CI builds the Stamp WebAssembly fixture before running integration tests. To reproduce locally: `rustup target add wasm32-unknown-unknown` and `bash extensions/build.sh stamp`.
- [Deployment](docs/guide/release.md) · [Установка и обновление](docs/guide/release.ru.md) · [Security reporting](SECURITY.md). The [RC acceptance record](docs/acceptance.md) is historical, not certification of this build.

## 1.0.0-rc.1 — private release candidate, not a stable release

- Tree operations: incremental validation with full fallback, segmented storage, link and search checkpoints, configurable branch constraints, permission-aware actions and reviewed background jobs. See [tree limits](docs/tree-next.md).
- Manager: parallel Russian and English message catalogs, localized before inserting user settings. Focus and control labels improved. Server responses, user content and account pages are not translated by the manager catalog.
- Operations: native init, doctor, version and readiness commands; opt-in aggregate metrics; systemd, Nginx and Compose examples; offline package script; acceptance workflow.
- Retention: opt-in expiration of pending registrations and associated fields during prune. No implicit deadline for existing installations.
- Updated SQLx and object_store with locked SQLite and XML dependencies. Review [security policy](SECURITY.md) and [release guide](docs/guide/release.md).
- Migration: no new schema step for this candidate relative to stage 375. Use offline schema plan/apply/check, never downgrade an upgraded database in place. A previous binary may rebuild checkpoints. Drain background work and stop all writers first.

This is not a license grant, signed release or guarantee of drop-in compatibility with other CMS products.
