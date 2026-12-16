# Terra CMS release notes

## 1.0.0-rc.1 — private release candidate, not a stable release

- Tree operations: incremental validation with full fallback, segmented storage, link and search checkpoints, configurable branch constraints, permission-aware actions and reviewed background jobs. See [tree limits](docs/tree-next.md).
- Manager: parallel Russian and English message catalogs, localized before inserting user settings. Focus and control labels improved. Server responses, user content and account pages are not translated by the manager catalog.
- Operations: native init, doctor, version and readiness commands; opt-in aggregate metrics; systemd, Nginx and Compose examples; offline package script; acceptance workflow.
- Retention: opt-in expiration of pending registrations and associated fields during prune. No implicit deadline for existing installations.
- Updated SQLx and object_store with locked SQLite and XML dependencies. Review [security policy](SECURITY.md) and [release guide](docs/guide/release.md).
- Migration: no new schema step for this candidate relative to stage 375. Use offline schema plan/apply/check, never downgrade an upgraded database in place. A previous binary may rebuild checkpoints. Drain background work and stop all writers first.

This is not a license grant, signed release or guarantee of drop-in compatibility with other CMS products.
