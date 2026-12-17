# Deploy and verify Terra CMS

[Русский](release.ru.md) · [Recovery](operations.md) · [Change log](../../CHANGELOG.md) · [Security](../../SECURITY.md)

**Terra CMS 1.0.0.** Upgrading from the first release candidate adds the `agent-expiry` table. Stop the writer, verify a backup and run `schema plan`, `schema apply` and `schema check` before restarting. The optional CLI and MCP tools are in preview. Use a fresh Linux environment. Choose either a native writer or Compose, never both for one database. Do not copy a production database or real secrets into test directories. All examples below assume the default SQLite layout.

## Install from an archive

Obtain the archive and a trusted SHA-256 separately. Compare the digest before extracting as an unprivileged user. From the extracted directory verify its manifest and identify the binary. Checksums detect corruption, not authorship. For an isolated local demo, run:

```sh
sha256sum -c SHA256SUMS
./terra-cms --version
./terra-cms init
./terra-cms doctor
./terra-cms schema plan
./terra-cms schema apply
./terra-cms schema check
./terra-cms serve --host 127.0.0.1 --port 8000
```

Open `http://127.0.0.1:8000/admin`. Read the owner password privately from `storage/admin.key`. Stop with Ctrl+C. The `init` command embeds the demo, creates private files and refuses existing `.env` or `storage`. If interrupted, inspect the partial installation; do not delete live data or regenerate existing keys. The archive is not a development checkout.

## Native production staging

Use a dedicated non-login user and group `terra`. In a **fresh** `/srv/terra` stage the binary and scripts. Run the following as the service user, replacing the domain with your canonical HTTPS origin. Give the service write access only to `storage` afterwards; make the binary and scripts root-owned and keep secrets readable only by the service account. Keep any additional environment in `/etc/terra/writer.env` and supply the same values to offline commands.

```sh
./terra-cms init https://example.org
export TERRA_SCHEMA_MODE=check
./terra-cms doctor --production
./terra-cms schema plan
./terra-cms schema apply
./terra-cms schema check
```

1. Review `deploy/terra.service`, copy it to `/etc/systemd/system/`, then run `systemctl daemon-reload` and `systemctl enable --now terra`. Review failures with `journalctl -u terra`. Memory sessions end on restart. The preflight checks writer settings and permissions, not database connectivity or external integrations.
2. Adapt `deploy/nginx.conf` inside the Nginx HTTP configuration. Replace every example domain and certificate path, configure renewal, retain host validation, adjust upload limits and login throttling, and run `nginx -t` before reload. This example serves one domain. Do not expose the upstream port, data directory or operational endpoints. Test HTTPS login, draft save, publication, restart and restore before opening traffic.

## Docker Compose alternative

From the source checkout build the native binary on Ubuntu 24.04 for the target Linux architecture. Docker copies this binary, not a local site. Use a unique project name. The first run uses a **new** named volume. Substitute your domain before initialization.

```sh
cargo build --locked --release
dc() { docker compose --env-file /dev/null -p terra-stage "$@"; }
dc build
dc run --rm cms init https://example.org
dc run --rm cms schema plan
dc run --rm cms schema apply
dc up -d --wait
dc exec -T cms terra-cms probe
dc logs --tail 30 cms
dc stop
```

The non-root process uses `/var/lib/terra` in the volume. Read the owner key there privately. Bind Nginx on the host as above. Override `TERRA_PORT` for the loopback binding if needed and update the proxy. The in-container port remains 8000. Never run `down -v` on a real installation. Back up the stopped volume and secure keys separately. The runtime image has no Python backup tooling; use the host or a dedicated backup runner with the correct volume and database.

## Monitoring and data retention

- On the writer, `terra-cms probe` checks loopback port 8000 using the host from `APP_URL`. Expect HTTP 204 and `X-Terra-Role: writer` from `/account/ready`. Alert on repeated failures; compare database head and logs before restarting. Never promote another writer automatically.
- Writer metrics are off by default. Generate an independent secret with `openssl rand -hex 32`, set `TERRA_METRICS_TOKEN` privately and restart. Scrape `/account/metrics` directly with the configured host and `Authorization: Bearer <token>`. Counters cover public page requests, cache hits, missing pages and server errors since start; the revision is a gauge. Watch error rates and disk space separately. Readiness is not a write test.
- Assign a data owner. Record purpose, access, legal basis, time limits and deletion responsibilities before collecting real data. Schedule `prune` in manager jobs. It clears expired sessions after 12 hours, codes after 15 minutes and autosaves after 7 days. Configure form-specific `retention_days` before removing definitions. Review failed jobs and verify cleanup.
- `TERRA_APPLICANT_DAYS` and `TERRA_AUDIT_DAYS` each accept 1–36500 days. Leave unset to disable the respective expiration. Applicant cleanup deletes pending requests and their fields together, not approved profiles. Audit cleanup skips pending events and limits each pass to 10000 rows. These settings require a restart and a successful prune job.
- Deletion is not global. For an authenticated erasure request review accounts, comments, attachments, rejected deliveries, queues, histories, media originals, external services, exports, logs and backup rotation separately. Document exceptions, restrict retained copies, and repeat necessary removals after a restore. Never promise that emptying trash erases historical versions.

## Release gate

See the [earlier RC acceptance record](../acceptance.md). For updates use the [offline upgrade checklist](operations.md). Do not apply a schema change until a backup has been verified. Roll back to a **separate restored copy** with the corresponding previous binary and secrets; reconcile changes made since backup first.
