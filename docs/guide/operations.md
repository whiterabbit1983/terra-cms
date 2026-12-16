# Installation, upgrades and recovery

[User guide](README.md) · [Русский](operations.ru.md)

This checklist is for the person responsible for a site, not a command sequence to run on a live installation. Examples assume Linux, a local SQLite database and private directories outside the project. Replace paths and verify which database the environment selects. For PostgreSQL, remote storage or replicas, also read the [operations manual](../operations.md).

## First installation

1. Follow [local setup](../../README.md) on an isolated machine. Run from the project directory. `./setup.sh` creates missing `.env`, `storage/admin.key` and `storage/site.json`; it does not refresh an existing database. To try `examples/studio.json`, copy it over the seed **only on a separate new installation before the first database start**. Do not remove a working database to change examples.
2. Build the release using the locked dependencies. The interface is embedded: rebuild after changing interface assets. Stop any previous instance before starting another writer. Run the server as an unprivileged user in the intended site directory.

```sh
./setup.sh
cargo build --release --locked
./target/release/terra-cms serve --port 8000
```

3. From another terminal request `curl -i http://127.0.0.1:8000/account/ready`. Expect HTTP 204 and `X-Terra-Role: writer`. Check the home page, owner login, draft, preview and publication. Restart and confirm persistence. Readiness does not test write capacity or mail delivery.

## Before accepting real traffic

- Terminate HTTPS at a controlled proxy. Allow only intended hosts, limit request sizes and sign-in rates, serve neither the project root nor private files. Set the public app URL and production environment, keep debug output off. Test cookies, session expiry and redirects. Never cache authenticated or private responses upstream.
- Keep one writer. Optional `TERRA_PUBLIC_REPLICA=1` nodes use the same release, primary database and file sources. Route only anonymous page reads there. Send accounts, administration, assets, forms and session traffic to the writer. There is no automatic failover. [Replica routing](../operations.md#public-page-replicas)
- Verify host time, SMTP, delivery retries, group access, backup age, available disk and memory, journal retention and privacy obligations. Back up the second-factor key before requiring MFA. Assign responsibility for failed jobs and blocked scheduled publications. Do not make a release decision from page count alone.

## Offline backup and rehearsal

Wait for jobs to finish or cancel those still waiting. Stop all nodes and freeze external writes. Use Python 3.11+ on Linux. Export the same storage variables as the server: the backup utility does not read `.env`. Choose a new backup path and a separate empty destination in a private location. These commands illustrate the default SQLite layout.

```sh
python3 scripts/backup.py create /private/site-01
python3 scripts/backup.py verify /private/site-01
python3 scripts/backup.py rehearse /private/site-01 --scratch /private/test
python3 scripts/backup.py restore /private/site-01 /private/rehearsal
```

Keep the matching executable, configuration, owner key, certificates, MFA key and other secrets separately. Protect and encrypt backups. External object storage requires a separately frozen mirror. For PostgreSQL use the [dedicated procedure](../operations.md#offline-backups), with a new destination database. Verification checks integrity, not trust or business correctness.

Reinstall the matching release in the restored environment. Map paths to **test** sources, isolate outgoing messages and integrations before startup. Check old accounts, overdue jobs and scheduled actions. Test public and private pages, media, downloads, login, history, one draft save and restart. Record the time taken and acceptable data loss. Store a verified copy off-host.

## Upgrade and rollback

Test the upgrade on a restore first. Check for settings named `tree_max_depth`, `tree_max_children` or starting with `tree_child_`. Drain the queue, stop all nodes and take a verified matching backup. From the installation directory, run the **new** binary against the intended database. Review the plan before applying; even a plan can create a missing SQLite file.

```sh
./target/release/terra-cms schema plan
```

Only after approval:

```sh
./target/release/terra-cms schema apply
./target/release/terra-cms schema check
TERRA_SCHEMA_MODE=check ./target/release/terra-cms serve --port 8000
```

Start the writer first, check readiness and the smoke scenarios above, then start matching replicas. If checks fail, keep traffic off, preserve logs and restore the old release with its matching database, configuration and files. There are no down migrations. Inspect pending mail, webhooks and publication jobs before resuming traffic. [Schema controls](../operations.md#controlled-schema-migrations) · [Scheduled backups](../operations.md#scheduled-backups)
