# Operational review: 50,000 and 100,000 resources

**Decision:** suitable for a single-instance pilot with a representative staging copy.
The measurements do not certify production capacity, high availability or reference parity.

## Reproduction

Build with `cargo build --locked` and run each command with and without `--race`:

```sh
python3 tests/scale.py --count 50000 --race
python3 tests/scale.py --count 100000 --race
```

[Four raw runs](scale-90.json), two per size. The first pair used the debug
server from 2fae271; the race pair also boxed the package-install command to
address a Clippy warning. No performance comparison between those builds is intended.
Each run creates a fresh SQLite site on loopback. Startup includes seeding the
database and waiting for the session endpoint, not generating fixture JSON.
One root, 100 sections, short published public documents, one template with a
chunk, breadcrumbs and stem search. No extensions. Shared host; not a load test.

| Observation, milliseconds unless noted | 50k ordinary / race | 100k ordinary / race |
|---|---:|---:|
| Startup | 5300 / 5515 | 10145 / 10595 |
| Manager branch median (10 reads) | 4.21 / 4.09 | 4.10 / 4.32 |
| Manager branch p95 (sample maximum) | 49.98 / 52.80 | 112.40 / 118.40 |
| Cached page median (100 requests, 8 clients) | 14.09 / 13.80 | 12.91 / 14.70 |
| Cached page p95 | 25.89 / 22.73 | 23.68 / 26.51 |
| First stem query, matches all documents | 1778 / 1644 | 3453 / 3442 |
| Chunk read and save | 1739 / 1738 | 3596 / 3558 |
| Two concurrent save responses, elapsed | — / 1725 | — / 3556 |
| Server peak RSS, KiB | 184312 / 207940 | 316776 / 321336 |

The race submits two different chunk bodies against one version using the same
admin identity. Both runs returned one 200 and one 409; a fresh public request
showed the winning body. This checks stale-write protection, not sustained write
throughput. The race runs include an extra commit in peak memory.

## Deployment gates

- **Editing:** branch medians hide first-use costs. Use the lightweight tree
  and element editor; avoid full-workspace saves over the 16 MiB request limit.
  Requests for one object still validate a whole snapshot. Several seconds per
  write and one serialized writer can be unacceptable for busy teams.
- **Public traffic:** measure cold starts, private branches, scheduled releases,
  realistic content sizes, uncached queries and index limits on your own data.
  These fixtures do not cover the fallback when the shared link table is disabled.
- **Extensions:** check the save-event payload budget before enabling packages.
  Review dependency plans and test rollback. Group activation has no group undo.
- **Security:** use TLS, private secrets and least privilege. Test role enrollment,
  recovery, denied branches and visitor rules independently. The manager tree
  is not a tenant boundary. Keep a separate copy of the MFA encryption key.
- **Recovery:** monitor timer failures and backup storage. Rehearse a full start
  from an isolated restore, including files and secrets. SQLite rehearsal checks
  identities and maintenance, not rendered output. PostgreSQL needs a fresh target.
- **Availability:** no cross-process snapshot/cache coordination. Do not deploy
  independent writers behind a load balancer. Measure sustained workloads and
  restart behavior before setting service objectives.

No new reference instance was used. The [earlier reference](migration-fixture.md) and
[workflow review](review-75.md) describe what the migration replay covers.
