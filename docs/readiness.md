# Terra CMS: release readiness review

[Русский](readiness.ru.md) · [User guide](guide/README.md) · [Deployment checklist](guide/operations.md)

> Historical baseline before stage 376. For the current status see [acceptance](acceptance.md).

**Decision: run a limited pilot, not an unrestricted 1.0 release.** A content site with a known editorial team, a single writer, an operator and a rehearsed restore is a reasonable pilot. Do not promise high availability, complete erasure, full English localization or reference compatibility on this evidence. Treat each public launch as a separate deployment decision.

Scope: working tree based on `4f2ff80` including stages 361–375, not just the committed branch. `Cargo.toml` still declares `0.1.0`. Evidence comes from source review, isolated functional tests and the preceding paired benchmark. The live installation was not used. No new reference installation, penetration test, external dependency advisory scan, accessibility certification or production failover exercise was performed.

## Release gates

| Priority and finding | Evidence and impact | Required decision or acceptance test |
|---|---|---|
| P0 for deployment: production boundary | `setup.sh` creates local defaults, including memory sessions. The repository supplies backup units, not a complete production environment. An HTTP 204 readiness response does not test a commit. | Operator: on staging verify TLS, allowed hosts, session handling, rate limits, file permissions, external sources, monitoring, writer restart and an actual draft save. Record who responds to a 503. |
| P0 for real data: recovery | `scripts/backup.py` and `tests/operations.py` cover an isolated restore. A snapshot is not the whole installation. Secrets, external mirrors and jobs need separate controls. | Restore a representative encrypted backup onto clean infrastructure, block outgoing deliveries, verify private files and access rules, measure downtime and data loss against agreed targets. Keep the matching previous release. |
| P0 for distribution: release identity | No top-level license, release changelog, security reporting policy or automated CI workflow was found in the repository. This does not exclude external processes. | Owner: settle distribution terms and third-party notices, publish support and reporting channels. Release engineer: tag the exact tested source and verify the artifact checksum, upgrade instructions and rollback on a clean build. |
| P0 if personal data is collected: retention | `src/store/revisions.rs` retains 50 site commits, but that is not a limit on physical page versions. Purge removes active records, not all history or backups. Forms, profiles, journals and media have different lifecycles. | Data owner: inventory stored data, authorize collection, test scheduled pruning and document how to process deletion requests across history, exports and backups. Do not use public media for private documents. |
| P1: single writer and large edits | `src/main.rs` serializes commits. Full workspace edits and previews can materialize all sources and hit a 16 MiB request limit. Additional anonymous nodes do not provide writer failover. | Test peak concurrent readers plus real editors, large bodies, mandatory hooks and slow storage. Agree on p95 latency, maximum memory and recovery time. Prefer the server table for large sites. |
| P1: jobs and delivery | `src/site/grid/queue.rs` commits the site and updates job status separately. A failure between them can leave an uncertain outcome. `src/delivery.rs` can retry delivery. | Simulate interruption around confirmation on a test site. Reconcile job IDs, site versions and journal entries before retrying. Require recipients to tolerate duplicate deliveries. |
| P1: English interface and accessibility | Authenticated `/admin?table&lang=en` still displayed Russian labels, including the resource heading and publication filter. `src/interface.rs` translates matching phrases only. A right-click menu and a visual builder require alternative input paths. | Check both languages end-to-end including validation messages. Test keyboard-only, touch, screen reader and contrast. Include Chromium and WebKit as well as Firefox before making support claims. |
| P1: reproducibility | The Firefox table test typed before the asynchronous shared-set dialog had appeared. It now waits for a visible field. Three consecutive repeats passed. This is a test fix, not proof of a UI defect. | Pin browser test dependencies in a documented CI environment, preserve logs on failure and run both database backends before release. |

## Evidence and limits

- Linux, Rust `1.100.1`, Python `3.12.3`, Node.js `26.15.0`, Firefox `146.0.1` and `puppeteer-core@26.1.0`. The 63 Rust tests and strict Clippy passed. An isolated release process returned HTTP 204 with `X-Terra-Role: writer`. Its SHA-256 matches [the measured build](tree-374.json).
- 21 Python scenarios passed. The 10 Firefox scenarios passed after the table synchronization fix. Four Node checks passed. The bilingual example test separately renders a draft, a published page, the README template, blocks and repeating fields. These checks do not exercise every optional integration.
- This pass used temporary SQLite installations. The preceding [stage 375 review](review-375.md) included tree and table tests on disposable PostgreSQL 17 and a replay of 11 recorded reference states. This is not a full PostgreSQL regression, a reference performance comparison or a demonstration of identical permissions.
- At 100,000 short pages, median review/commit of a 201-page copy fell from 434.96/603.25 to 84.13/262.84 ms in the [paired experiment](review-375.md). Descendant reads rose from 2.63 to 2.89 ms. Three sequential cycles are not a capacity or availability guarantee. In particular, they do not measure queue latency or a million-page mixed workload.

## Reproduce the functional checks

Use a clean checkout in a disposable environment without production secrets, database URLs, storage or delivery settings. Install Python `requests`, Firefox and a compatible Puppeteer Core in a separate Node directory available to tests via `NODE_PATH`. The scripts use temporary sites; some terminate their own test server abruptly. Do not run these commands against a deployed installation.

```sh
set -e
cargo build --locked
cargo build --locked --release
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python3 tests/docs.py
python3 tests/guide.py
for t in operations archive staff editorial content media components community seo queries replica body_store tree tree_review tree_jobs table checkpoint crash locality grid smoke; do
  python3 "tests/$t.py"
done
for t in workspace grid table builder editorial staff themes library seo queries; do
  python3 tests/browser.py "--$t"
done
for t in content grid queries seo; do
  node "tests/$t.cjs"
done
```

**Pilot exit criterion:** record an owner and evidence for each applicable gate. Ask an editor and a reviewer who did not develop the system to publish, correct and restore a test article using only the manual. Record failures and time to completion. Do not equate development stage count with readiness.
