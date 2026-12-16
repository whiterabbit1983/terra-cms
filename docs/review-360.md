# Live tree and trash comparison · 360

Fresh MODX Revolution 3.2.4-pl installation, PHP 8.3 CLI, MariaDB 11.8.9.
The [official archive](https://modx.s3.amazonaws.com/releases/3.2.4/modx-3.2.4-pl.zip)
was verified before extraction (SHA-256
`2f594240d58c1c003de89eb5f50f615ee177ec624f48d8494476197048b7adc2`).
No Extras. All services ran on an isolated internal network. Temporary
credentials, files, containers, network and custom image were removed.

## Method

Each run initialized mgr and signed in with the installation owner through
Security/Login. Resource/Create produced published Routes (2), its published
child Pines (3) and its draft child Notes (4) in context web using template 1.
Then Resource/Duplicate on 2 used three combinations of name,
duplicate_children and published_mode: Short/0/preserve, Full/1/preserve,
Draft/1/unpublish. Next came Delete 2, Undelete 2, Delete 3, Delete 2,
Undelete 2, Delete 2 and EmptyRecycleBin. Each processor reported success.
[Recorded rows](modx-360.json) are ordered by ID, excluding the home page.

`python3 tests/tree_review.py` seeds the corresponding three Terra pages,
performs authenticated API operations and compares **every state** with those
observations. The test maps the MODX root parent 0 to Terra home 1 and
checks IDs, parents, published and deleted flags, not titles or URLs.
It replays the Terra side only. No timing or browser equivalence is implied.

## Findings

- Roots-only preservation produced one published copy, ID 5. Recursive
  preservation copied the parent and both children (6–8) with flags 1/1/0.
  Unpublished copies (9–11) had flags 0/0/0. Terra defaults to draft, so
  preservation requires explicit opt-in. Terra uses suffixes on aliases
  rather than the processor's supplied replacement title.
- Trashing 2 also trashed 3 and 4 without clearing publication flags.
  Restoring 2 restored both children, including when 3 had been trashed
  separately **before** its parent. Check the preview: restoring a branch
  can expose a previously removed child. Terra also supports a single-page
  restore, not exercised in this comparison.
- Clearing the bin removed 2–4 without affecting the copies. The MODX bin
  contained exactly that subtree. Terra purged a selected branch; this does
  not demonstrate identical behavior with unrelated trash or historical data.

Scheduling, permissions below owner, TV remapping, nested domain boundaries,
extensions, physical erasure and multi-user behavior were not compared here.
