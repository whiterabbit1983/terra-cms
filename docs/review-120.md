# Development and recovery rehearsal

Run from the repository root on Linux with Python 3.11+, Requests and enough
temporary space for a release binary, two sites, a backup and its restored copy:

```sh
cargo build --release --locked
python3 tests/operations.py
```

The test uses disposable directories, random loopback ports and the optimized
binary. It removes inherited Terra, app and session configuration. No existing
site is opened. The test stops all its servers before copying the database.

## What passed

1. A development installation changed a footer and public setting. The transfer
   export contained no pages.
2. On another installation the test planned and applied the migration ledger,
   enabled strict schema checks and saved a different local article.
3. Previewing a merge left the public site unchanged. Changing a setting after
   approval invalidated the confirmation. The reviewed bundle published the
   footer without replacing the local article.
4. After 52 further configuration revisions, the initial footer source remained
   readable beyond the 50-snapshot retention window.
5. The test created, rehearsed and restored an offline SQLite bundle to a new
   path. It staged the actual release executable, verified the backup again,
   activated the first slot, checked the restored schema and started the site
   via the active symlink.
6. Both the transferred footer and local content survived. A newly authenticated
   owner read the historical footer and saved it as a new revision. The article
   stayed unchanged and the promoted footer disappeared.

## Additional evidence

- The HTTP suite exercises both SQLite and PostgreSQL, including migration
  planning, rejection of pending steps, idempotent application and restart.
  The migration unit test forces a failing DDL step and a changed checksum.
- The extension suite checks an acknowledged commit, a failing guest, retries,
  administrator authorization, stale state tokens and custom field validation.
- `tests/webhook.py` checks the HMAC over the raw body and attempt timestamp
  against a loopback receiver. The first request returns 503; the receiver
  verifies that the retry carries the same event. No external service is used.
- `tests/replica.py` checks two processes and one database; `tests/replay.py`
  and `tests/walks.py` exercise imported content and the sample site.

## What this does not prove

This uses one build in a new slot, not a downgrade or compatibility test across
releases. The test computes a local digest to exercise the verifier; operators
must obtain an independent trusted digest in deployment. Strict mode covers
registered migrations, not the physical integrity of all legacy tables.
The rehearsal does not transfer accounts, packages, scripts, live assets or
file bindings through the configuration API. Backups and deployment procedures
must cover those separately. Isolate restored installations from production
webhooks, SMTP and scheduled work before starting them.
