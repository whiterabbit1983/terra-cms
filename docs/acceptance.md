# Terra CMS 1.0.0-rc.1: acceptance record

[Русский](acceptance.ru.md) · [Install and operate](guide/release.md) · [Baseline audit](readiness.md)

**Decision: private candidate, not an unrestricted stable release.** This record concerns the working tree based on `4f2ff80`. No release tag, support commitment, public distribution rights or independent certification is implied.

## Implementation and evidence

- 376–377. The sign-in and manager assets use 1605 parallel keys in `resources/ru.json` and `resources/en.json`. Static checks reject unknown markers and unsafe catalog characters. Stored text is not translated. Text from the API, extensions and separate account screens needs a separate localization pass; catalog parity is not translation QA.
- 378–379. Keyboard skip link, focus styles, labels, contrast and dialog names. Playwright: Chromium 145, Firefox 146 and WebKit 26 navigated the manager. Axe checks in Chromium covered the login and 5 initial manager views. Two initial findings were corrected. This is not a full WCAG assessment or a real Safari device test.
- 380–381. Private systemd unit, TLS proxy and non-root container. The unit passed static verification in a temporary filesystem, not a live systemd boot. An isolated Compose test covers first installation, proxy validation, host-aware health checks, restart and removal of the test volume. The local certificate is not a real domain or certificate renewal test.
- 382–384. Native initialization refuses an existing site. Configuration checks, readiness and optional process metrics are distinct. Temporary writer tests checked private key permissions, invalid settings, default metrics denial, token access and retention.
- 385–386. GitHub Actions workflow checked locally with actionlint, not yet run by a hosted runner. Updated SQLx and object_store. RustSec reported no known vulnerabilities in the new lockfile; one maintenance warning remains: `RUSTSEC-2026-0543` for `chrono` via `object_store`. Track upstream before release. Browser dependencies were installed from the lockfile and checked with npm audit. See [security reporting](../SECURITY.md).
- 387–388. Opt-in cleanup removes expired pending registrations and associated fields together. On SQLite the previous build wrote a test page; the candidate applied the schema, preserved public output and wrote a new revision that survived restart. The previous binary then wrote to a separate restored copy. PostgreSQL 17 passed tree, server table and SEO checks. MinIO passed the HTTP suite. This does not demonstrate production failover.
- 389–390. Private Linux archive with SHA-256 manifest and separate digest. Release binary tested here: `ff01224c0981ea527a7c2e3415be4cc2d46b353fd44ca9d64003f994d1584cbe`. Previous stage 375 binary: `874779020319875095900d08296b85d1d200d2b7402fda5d3aed4d9294ab2b5b`. These identify local binaries only; they do not sign an archive.

## Reproduce in a clean checkout

Use a disposable Linux host with Rust, Python with requests and Pillow, Node, Docker Compose, OpenSSL and no production environment. Provide a trusted previous executable outside the checkout. The browser installer can install OS packages. The deployment test creates and removes its own volume. Never point these scripts at a deployed site.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
cargo build --release --locked
cargo audit
npm ci --prefix tests --ignore-scripts
npm audit --prefix tests
tests/node_modules/.bin/playwright install --with-deps chromium webkit firefox
python3 tests/browser.py --engines
for t in docs layout guide installation checkpoint tree tree_jobs table operations; do python3 tests/$t.py || exit 1; done
python3 tests/upgrade.py --previous /path/to/previous/terra-cms
bash tests/postgres.sh
bash tests/deploy.sh
bash scripts/package.sh
```

## Before a public tag

1. Owner: choose the license and distribution model, review third-party notices, publish a monitored private contact and support policy.
2. Operator: verify a real staging domain and service manager, access boundaries, uploads, mail, backups, rollback and measured recovery targets with representative data. Confirm retention and erasure responsibilities.
3. Reviewers: complete manual accessibility, language and security reviews. Have independent users publish, correct and restore content from the manual. Resolve the intermittent Firefox theme-preview diagnostic observed once; subsequent repeated runs passed but the cause is not established.
4. Release engineer: run CI on the exact candidate commit, review warnings, build from a clean checkout, verify upgrade and restoration, sign and tag only the approved build.
