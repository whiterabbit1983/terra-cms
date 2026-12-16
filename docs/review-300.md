# Visitor and editorial workflows at stage 300

## Evidence and boundaries

This review uses the [official MODX documentation](https://github.com/modxorg/Docs/tree/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en) (pinned 3.x snapshot), not a new running MODX instance. The earlier [MODX 3.2.4-pl fixture](modx-live.md) covered migration and public pages, **not** Login or FormIt. The Terra [replay](../tests/replay.py) rechecked the recorded content scenario. The figures below measure Terra only. Feature counts are not a parity percentage.

| Task | MODX reference | Terra outcome and remaining difference |
|---|---|---|
| Collect extra profile fields | [Users and profile data](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/building-sites/client-proofing/security/users.md), [Login.UpdateProfile](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extras/login/login.updateprofile.md) | Private visitor profile, optimistic edits, four types for custom values. Separate staff identities. No arbitrary nested extended properties or public user directory. |
| Control registration | [Login.ConfirmRegister](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extras/login/login.confirmregister.md) | Manual or automatic admission, optional address verification **after** admission. This is not emailed activation before login. Automatic admission immediately unlocks wildcard branches. |
| Restrict a member area | [User groups](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/building-sites/client-proofing/security/user-groups.md) | Branch rules follow ancestry. The demo protects the weekly exercise, not the public sign-up form or public media. Group assignment and manager access remain separate. |
| Route after login and customize account details | [Login](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extras/login/login.md) | Local document IDs, text chunks and safe single-pass field insertion. No arbitrary redirect parameters, HTML profile templates or per-context login chains. |
| Process a public request | [FormIt hooks](https://github.com/modxorg/Docs/blob/68d9a8fdd0c5bb1bd8e810c34be057f8be06b69e/en/extras/formit/formit.hooks/index.md) | Select and checkbox conditions, one small private attachment, a fixed sequence of optional steps, audited receipt and internal notice. No programmable pre/render hooks, CAPTCHA or retryable email. |
| Edit large sites | [Earlier workflow review](modx-review.md) | Server paging, independent saves and a sandbox preview now avoid the full workspace for routine text edits. The complete visual builder still downloads a snapshot. No cross-product throughput comparison. |

Login and FormIt are Extras in this reference, not claims about default core behavior. See [account setup and demo](community.md), [broader acceptance scenarios](product-parity.md) and [earlier package and infrastructure review](review-105.md).

## Verification

- [Community HTTP fixture](../tests/community.py): SQLite and PostgreSQL 17, disposable SMTP, stale saves, registration and revocation, schema changes, conditional validation, receipt replay, attachment and export permissions. The expiry boundary has a separate SQLite test.
- [Club fixture](../tests/club.py) and [Firefox driver](../tests/club.mjs): a real signup, private branch, account edit, conditional booking with a text attachment, sign-out, manager inspection and strict SQLite restart. The browser test uses a separate context for the manager.
- With the stage 285 release as TERRA_TEST_PREVIOUS_BINARY, [table.py](../tests/table.py) upgraded one temporary SQLite site and compared the saved page's HTML. This does not demonstrate general downgrade safety.

## Resource workspace measurements

[Baseline 04e98e6](table-300-before.json), [intermediate 8ff53e8](table-300-intermediate.json), [final](table-300.json). Each JSON identifies its release binary by SHA-256. Run `python3 tests/table_scale.py --binary PATH --output FILE` separately per build. Local loopback, one client, fresh SQLite databases, short synthetic pages with a highly ordered ID distribution. Each read cell is the median of five repeats after a first read (cold timings in JSON). Write medians cover three checked 256-page replacement/undo cycles, without queue delay. Linux peak RSS in KiB comes from RUSAGE_CHILDREN and is the cumulative high-water mark for terminated children up to that size, not isolated heap usage.

| Rows | Measurement | Baseline | Intermediate | Final |
|---:|---|---:|---:|---:|
| 100000 | deep (ms) | 3.19 | 2.94 | 2.85 |
| 100000 | label (ms) | 8.29 | 9.11 | 7.75 |
| 100000 | tv (ms) | 4.70 | 3.29 | 2.60 |
| 100000 | sorted (ms) | 7.73 | 14.47 | 7.73 |
| 100000 | combined (ms) | 4.69 | 5.76 | 5.07 |
| 100000 | replace review ms | 447.35 | 87.82 | 68.75 |
| 100000 | replace commit ms | 719.31 | 208.07 | 193.15 |
| 100000 | undo review ms | 759.59 | 227.89 | 172.88 |
| 100000 | undo commit ms | 974.93 | 341.15 | 316.61 |
| 100000 | peak child KiB | 656864 | 258376 | 256076 |
| 250000 | deep (ms) | 2.19 | 2.30 | 2.65 |
| 250000 | label (ms) | 15.13 | 17.46 | 15.70 |
| 250000 | tv (ms) | 7.84 | 4.21 | 2.94 |
| 250000 | sorted (ms) | 13.36 | 32.02 | 12.22 |
| 250000 | combined (ms) | 6.46 | 10.11 | 6.99 |
| 250000 | replace review ms | 991.60 | 257.36 | 199.00 |
| 250000 | replace commit ms | 1496.00 | 599.88 | 476.98 |
| 250000 | undo review ms | 1630.12 | 594.08 | 516.89 |
| 250000 | undo commit ms | 2511.96 | 879.27 | 859.79 |
| 250000 | peak child KiB | 1598596 | 606004 | 613860 |

Deep reads the last 25 rows. Label searches for "resource 9876"; TV tests an exact local price. Sorted uses publication flag then descending ID. Combined intersects price, direct parent and descending ID. The intermediate window partition regressed on ordered inputs; the final implementation checks for already ordered or reversed runs before partitioning. Combined reads remained slower at both sizes, as did deep and label reads at 250k. Repeated TV lookup, batch writes and memory improved in this fixture.

The [additional run after building](table-300-build-run.json) of the same final executable returned slower timings and an identical 1,394,312 KiB high-water mark at both sizes. It ran in a shell that also built the executable; the cumulative child figure cannot be attributed to the CMS alone. The table uses a fresh invocation separate from compilation. These short sequential runs are sensitive to host load, not a significance test, saturation benchmark or capacity guarantee.

## What remains architectural work

The writer still retains the complete current snapshot and clones reference vectors, and some validation and comparison steps traverse all pages. Authorized visibility checks, selection and final commits cannot be skipped. Planning outside the lock allows two simultaneous plans, not independent writers. A stale plan must be reviewed again. Public replicas are for anonymous reads, not failover. Realistic mixed workloads, less ordered titles, larger bodies and longer concurrency tests remain important.
