# Mixed workload on the optimized server

This is one local run on a shared Linux host at e8ee624 (Rust 1.100.0,
Python 3.12.3). The [raw report](load-104.json) includes a short preliminary
phase using the [stage 90 fixture](review-90.md) and a separate sustained phase.

```sh
cargo build --release --locked
python3 tests/scale.py --binary target/release/terra-cms --count 100000 --race --seconds 120
```

The test seeds fresh SQLite storage with 100,000 short public documents and
starts one writer on loopback. After the preliminary tests it runs eight
persistent reader sessions over 64 paths, with a 20 ms pause per client between
reads. A ninth client reads and edits one different document, checks that the
version advanced exactly once, then checks the new body over public HTTP.
It waits ten seconds between edits. Page reads verify the winning template
marker and correct page identity. Errors abort the test; no application retries.
The server logs go to stderr, not the report.

| Observation | Result |
| --- | ---: |
| Sustained interval | 120.02 s |
| Checked public reads | 36043 |
| Completed reader requests per second, including pauses | 300.3 |
| Reader median / p95 / p99 | 3.86 / 13.76 / 25.31 ms |
| Slowest reader | 123.78 ms |
| Verified edits | 12 |
| Edit GET + POST range, excluding public verification | 333.33–483.73 ms |
| Peak process RSS across all phases | 564648 KiB |

Before the sustained interval, two updates based on one chunk revision returned
200 and 409. The winning body was verified. The stem index was
already warm by the time concurrent reading and editing started.

The workload is deliberately paced, not a saturation test. Repeated reads of
mostly cached public pages do not model private branches, large TV values,
extensions, TLS, a remote database or many editors saving simultaneously.
Two minutes cannot establish long-term memory stability. Peak RSS includes
startup and previous snapshots; it is not a steady-state memory estimate.
Run a longer test with representative data before setting capacity targets.
