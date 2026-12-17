# Immutable Runtime: evidence and remaining work

[Русский](runtime-acceptance.ru.md) · [Deployment guide](immutable.md) · [Completion criteria](immutable-scope.md)

This is a capability review of the preview, including the Development changes through 073a07c. It is not a checklist certifying all numbered roadmap stages, or the release record for the classic server. Each test uses disposable data. Run from a trusted checkout; never point the fixtures at an installation.

| Boundary | What was exercised | Still outside this evidence |
|---|---|---|
| Development | `tests/source_editor.py --browser`: drag and reorder Markdown blocks, sanitized unsaved preview, history and two editors competing on the same page. Chromium, Firefox and WebKit. | Not real-time collaboration. Ambiguous edits require a choice. No automatic merge of deleted files, arbitrary HTML layouts or Git branches. |
| Build and trust | `tests/runtime.py`, `tests/immutable.py`: unsigned startup, tampering, wrong trust pin, deterministic ordinary build, draft and manager exclusion. `tests/native_site.py`: both profiles compiled with a binary asset and an empty file, signature verification, altered resource rejection and startup without PATH. | These local checks ran on Linux ELF. Optional Cargo build needs trusted source, an offline dependency cache and an isolated build host. Not a compiler for arbitrary dynamic scripts. |
| Operator | `tests/commerce.py --browser`: member invitation, login, order, acceptance, private history, key replacement, HTTPS cookie and logout. Chromium, Firefox and WebKit. API tests cover moderated comments, record projection, private uploads, quotas and concurrent stock decisions. | Not a general portal acceptance test. No production anti-abuse evaluation or moderation of arbitrary file types. |
| External services | Local SMTP receiver and local Stripe protocol double: single-use codes, expiry checks in implementation, session revocation, mismatched totals, bad signatures, delayed notifications and owner lookup. | No external delivery, provider sandbox or real charge tested. Dispute adjudication and actual bank transfers have not been tested. |
| State | `tests/immutable.py`: migration rollback and inconsistent history, SQLite restore. `bash tests/postgres.sh`: PostgreSQL 17 binary COPY, wrong site rollback, rejected overwrite, restored business rows, credentials excluded. | Use the same CLI for restore. No general downgrade, point-in-time recovery, measured recovery objectives or tested cross-version PostgreSQL portability. |
| Delivery | `tests/release_https.py`: local CA, redirects, artifact replacement. `tests/immutable.py`: pending journal blocks operations until checked readiness and explicit acknowledgement. Rust tests inject failed starts and recovery. | No live production certificate, remote orchestrator or automatic repair after deployer death. Verify the backup separately. |
| Isolation | `tests/site_isolation.py`: two UIDs in a disposable container, separate applications, SQLite, processes and sockets. `tests/immutable_sites.py`: four sites, different trust roots and 400 HTTP requests. | Shared kernel, proxy, host administrator and deployment account are trust boundaries. No AppArmor or SELinux enforcement test, permanent multi-tenant load or independent audit. |
| Restart | `tests/socket_activation.py` on a real non-root systemd user manager. A prior run exposed an empty response at shutdown. After pausing accepts, three consecutive runs completed nine restarts, 394 traffic probes and nine split-header requests without observed failures. | Not the privileged system-wide unit. A 300 ms header grace period is finite. No guarantee of uninterrupted service for slow clients or saturated queues. |

## Additional checks

- [Windows Server 2025 job at ce2c27d](https://github.com/whiterabbit1983/terra-cms/actions/runs/50053579520/job/154306106401): the Windows job completed before a later push cancelled the remaining workflow. A bundled debug executable produced Strict and Operator PE files. Both passed altered-byte rejection and HTTP route checks without developer tools in PATH. No Windows service or NTFS isolation test.
- The editor browser suite additionally creates and arranges a shared component, checks escaped tag-like content, and previews unsaved layout changes.
- The three-engine shop test additionally moderates public PNGs and checks that suspension suppresses approved images and activation restores visibility. API checks cover quota, malformed input, withdrawal and member administration. PostgreSQL restore exercises migration 9.
- The local provider double exercises scheduled checks after restart, changed charges, refund amounts, dispute flags, owner confirmation and a mismatched refund response that must not trigger resubmission.

### Shop recovery and macOS

- `tests/commerce.py` and `tests/postgres.sh` stop the first Operator, snapshot it, restore into another SQLite file or a separate PostgreSQL 17 database and role, and boot that same application on the copy. The drill rejects both prior cookies, logs in with an existing key and compares ten HTTP responses, including the paid order (local provider double), original quote, stock, member audit, private and public record views, comments and gallery. Private and published file bytes are compared separately. Timings cover only a small fixture, not production RTO/RPO. Never point a recovery rehearsal at live mail or payment services.
- [macOS 15 job at e4afae2](https://github.com/whiterabbit1983/terra-cms/actions/runs/50061194235/job/154332122905): both profiles built and served from .app bundles; altered executable, resource and launcher metadata rejected by verification. No notarization, Intel runner or system service tested in this job.

### PostgreSQL site boundaries

In a **new dedicated database** named company, connected as its administrator, the following is the tested privilege pattern. Provision authentication separately (e.g. SCRAM via the administrative password prompt). Use unique database and role names per site and for recovery. Do not apply these revocations to a shared existing database.

```sql
CREATE ROLE company_app LOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS;
REVOKE ALL ON DATABASE company FROM PUBLIC;
GRANT CONNECT ON DATABASE company TO company_app;
REVOKE ALL ON SCHEMA public FROM PUBLIC;
GRANT USAGE, CREATE ON SCHEMA public TO company_app;
```

Run the schema grants while connected to the correct database. The Operator role must create and migrate its own tables; it is not the database owner. Restrict pg_hba.conf and other database grants as well. A database server administrator remains trusted. The PostgreSQL 17 fixture verifies that two application logins and a recovery login cannot connect to the neighboring site database or switch to the bootstrap administrator. It also forces row-level security to hide all orders and checks that snapshot creation fails without publishing a partial backup. This is not a general database hardening audit.

### Offline upgrade rehearsal

Run `python3 tests/operator_upgrade.py --previous /trusted/builder-8 --current /trusted/builder-9` on Linux with the two trusted standalone builders (migration levels, not product versions). The tested transition 8 → 9 used a fresh invited member and temporary SQLite database. An ordinary upgrade retained the account and session. A code-only rollback was rejected without moving the active link. Restoring the pre-upgrade backup into a second database allowed login on the old binary but rejected the old session cookie. This does not restore orders written after the snapshot.

## Two-site TLS proxy rehearsal

`python3 tests/immutable_proxy.py` starts two signed Operators on private Unix sockets and a non-root Nginx container bound to a temporary loopback port. It uses disposable certificates with hostname verification and the deployment template for two virtual hosts. Both deliver the correct compressed file; mismatched SNI and Host return 421, Office is denied, health and manager routes are hidden, oversized contact requests return 413 and each site's separate rate limit returns 429. Keep the SNI and Host checks in sync when replacing example.org. This is not a public DNS, certificate renewal or VPN test. The shared proxy remains trusted.

## Further local checks

- The editor browser suite covers moved IDs, separate line edits, disabled form creation, field ordering, public model projection and missing dictionary entries. Conditional HTTP tests cover identity and gzip variants.
- SQLite and PostgreSQL exercise simultaneous cancellation and stock return, existing checkout refusal, live backup scheduling, interval skips, locking, retention and rejection of unsafe backup files. System timer installation remains a host check.
- The packaged upgrade rehearsal also passed for migration 9 → 10. The Linux plan now checks signed record compatibility separately from migration history.

## Optional SELinux reference policy

For an enforcing staging host, review deploy/terra_company.te, deploy/terra_company.fc and deploy/immutable-selinux.conf together. Substitute a distinct short lowercase alphanumeric ID for company in paths, module names, types and filenames. Remove the SQLite sections in **both** policy files for Strict. This example assumes the direct per-site Unix socket, an optional trusted httpd_t proxy and no network egress. It does not cover inherited sockets, external services or the backup process. Keep the existing systemd sandbox and filesystem permissions.

`python3 tests/selinux.py` compiles four packages (two site IDs, two profiles) using checkpolicy, semodule-utils, m4 and selinux-policy-dev. No kernel changes. Compilation is not a link or enforcement test against the host policy. Have the administrator verify local reference-policy interfaces, transitions and file contexts, especially /run aliases. Label **each new slot before activation**. Install the matching drop-in for that instance only. AssertSecurity checks availability, not enforcing mode. Check getenforce, process and file labels, proxy readiness, database writes, restart and cross-site denials in audit logs. Never grant broad access to silence a denial.

## Optional AppArmor 4 policy

`deploy/immutable.apparmor` targets the supplied systemd layout on Linux with Unix HTTP and local SQLite only. On a staging host make a separate copy for each site. Replace every occurrence of company with a single short lowercase alphanumeric instance ID, never a wildcard or list. For Strict delete both /var/lib rules. Check library paths for your distribution. Do not grant the service access to /etc/terra: systemd reads its environment before execution.

Compile the copy first with `apparmor_parser -K -S PATH >/dev/null`. The repository test `python3 tests/apparmor.py` compiles both variants for two names without loading anything. A host administrator must install and load the reviewed enforcing profile using distribution procedures, then install `deploy/immutable-apparmor.conf` in that instance's service.d directory, reload systemd and restart. Check the actual service label in /proc/PID/attr/current, audit denials, verify readiness, restart, backup and SQLite writes. Check that the host refuses start without the required profile. Keep the systemd sandbox, per-site users, private network and socket permissions: allowing Unix stream sockets alone does not isolate clients. Do not enable this template unchanged for PostgreSQL, SMTP or payment egress. Kernel enforcement and SELinux are not covered by the parser test.

## Mixed workload

`python3 tests/commerce.py --load` runs twelve clients against a temporary shop. Each flow creates an order, retries with the same key and reads the catalog. It then pages through all pending orders, checks each ID exactly once, filters by order and rejects malformed cursors. PostgreSQL uses a smaller run in its private Docker suite.

| Local debug run | Flows | HTTP requests in timed portion | Elapsed | p95 per three-request flow |
|---|---:|---:|---:|---:|
| SQLite | 1,000 | 3,000 | 13.83 s | 214.7 ms |
| PostgreSQL 17 | 205 | 615 | 2.03 s | 170.6 ms |

These are single loopback observations under other build activity, not comparable database benchmarks, production throughput targets or sustained-load results. The HTTP client and connection setup are included.

## Before deployment

Rehearse on the intended domain under the actual reverse proxy, TLS, system service, resource limits and network policy. Restore representative data offline, verify orders, business records and objects, time the recovery and document rollback ownership. Exercise provider test credentials and restricted outbound access. Require independent security review and operator acceptance before treating this preview as a production release.
