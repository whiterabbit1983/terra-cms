# Storage, editing and continuity

## 316 · Batch verified source reads by digest

Reconstruction of a full or selected revision groups references by digest, streams up to 64 distinct keys per query inside the original transaction and shares one immutable string per digest. Missing or corrupt sources abort the read. Legacy inline rows remain supported.

## 317 · Load externalized writer bodies on demand after restart

Set TERRA_LAZY_WRITER=1 for eligible sites. A restarted writer can serve public documents and authorized single-page reads from immutable body keys without keeping all large sources. Full workspace, body searches and mutations materialize a private complete snapshot before access. Commit preparation rejects unresolved bodies. Bound files and Search templates or chunks stay eager; default off.

<!-- next -->
