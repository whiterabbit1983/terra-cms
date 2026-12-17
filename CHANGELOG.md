# Terra CMS release notes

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
