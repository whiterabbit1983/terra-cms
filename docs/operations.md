# Operations

[English](../README.md) · [Русский](../README.ru.md)

## Local setup

Use Linux or macOS with Rust 1.99+, Cargo, a C compiler, OpenSSL and a POSIX shell. Run `./start.sh` in the project directory. This calls `./setup.sh` and `cargo run --locked`. The first build can take several minutes. Manager assets are embedded at compile time. Run one application process per database.

The setup script creates missing files only. On the first connection to an empty database, the application seeds it from `storage/site.json`, initially a copy of `demo.json`. Changes to the seed do not affect an existing database. Back up before upgrading. Existing local databases are reused.

The default location is `storage/terra.sqlite`. To start with a dedicated PostgreSQL database instead, set `TERRA_DATABASE_URL` in the environment or private `.env` before launch. Example: `postgres://terra@127.0.0.1/terra`. Allow table creation in an empty schema. Use a protected connection and keep credentials out of version control. Switching databases does not migrate records: export a snapshot first and import it into the new site. Accounts, images and packages must be handled separately.

Use a dedicated **public** directory for `TERRA_MEDIA_MOUNT` if enabling an external media source. Mount remote storage at the OS level first. The external source is read-only through the manager; all supported files are publicly downloadable. Never point it at the project, private documents, a home directory or a secrets directory. The writable tree is `storage/public`. Paths use letters, numbers, underscores, dots and hyphens, with no hidden segments. Uploads are limited to 1 MB; public file reads to 16 MB. The file manager accepts JPG, PNG, GIF, WebP, PDF, TXT, MD, HTML, HTM, CSV, MP3 and MP4. File-backed pages read UTF-8 TXT, MD, HTML or HTM files up to 1 MB from `local/` or `external/` and apply the usual body sanitization. The underlying file is public even if the page is a draft. Non-images download as attachments. The image library stores separate public records at `/media/{id}`.

## Security and backups

- Do not expose the development server directly. For evaluation keep it on loopback. Before deployment review TLS, trusted Host routing, request limits, login throttling, backups, logs and permissions. Do not serve the project directory.
- Configure DNS and proxy routing separately. Set bare lower-case domains without port or scheme. The Host header selects a domain root, not an access boundary. Unmapped hosts use the default tree unless the home page has an explicit domain. Restrict allowed hosts upstream.
- Rotate the owner's key with the server stopped: `openssl rand -hex 24 > storage/admin.key`. A restart clears in-memory sessions. New users receive a generated key displayed once; revoking their account prevents use on later requests.
- Built-in editor and viewer roles can read drafts. Custom roles see tree metadata, site elements and media; page bodies and fields outside their group are masked unless granted read_all. Policies are for manager editing, not private public-facing pages. Do not put credentials in the site snapshot.
- Policy grants: edit is required to save, create adds pages, publish controls publication state, schedule, moves, slug and language, trash controls soft deletion and restoration, upload controls library uploads. Editing an already published page changes the live text on save; there is no separate approval queue. Only administrators change domains, permanently delete pages, edit elements, manage packages and modify the file tree.
- Trust administrators and imported code. Audit scripts and templates before enabling them. Restoring a snapshot also restores policies and element code. Deleting and recreating a policy under the same name can restore grants to existing accounts.
- Back up the database, private configuration, owner key, public files and external storage. Stop the process before copying a local database; use a consistent backup for a remote database. Protect snapshots and backups like private site data.
- Limits: 500 pages, 32 levels, 1.5 MB per compact site snapshot, 50 revisions, 32 MB in-memory page cache. Multiple application processes do not coordinate snapshots or cache invalidation.

## Verification

```sh
cargo test --locked
cargo clippy --all-targets -- -D warnings
python3 tests/smoke.py
```

The HTTP smoke test requires Python 3 and requests. By default it uses a temporary site. Set `TERRA_TEST_DATABASE_URL` **only** to a disposable empty test database: the test writes there and does not clean it up. For extension coverage build the [sample](extensions.md), then run `TERRA_TEST_WASM=1 python3 tests/smoke.py`.
