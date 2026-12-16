# Live administrative comparison · 345

Historical result. The later [tree comparison](review-360.md) exercises the new optional preservation switch.

This was a separate, fresh MODX Revolution 3.2.4-pl installation using MariaDB
11.8.9, the PHP 8.3 CLI image, and no Extras. The [official release archive](https://modx.s3.amazonaws.com/releases/3.2.4/modx-3.2.4-pl.zip)
was verified before extraction (SHA-256
`2f594240d58c1c003de89eb5f50f615ee177ec624f48d8494476197048b7adc2`).
The installer ran on an isolated internal network. No manager or database
ports were exposed. The temporary installation, containers, network and
custom PHP image were removed.

Unlike the [public comparison](review-330.md), this exercise used MODX's
manager processors, not direct resource object saves. Each step initialized
the mgr context and signed in through Security/Login with the disposable
installation owner. The test invoked runProcessor and checked both its
success response and stored id, parent, pagetitle, published and deleted
flags. This tests administrative operations, not clicks in the MODX manager.

## Observations

| Operation on the original | MODX published/deleted | Terra published/deleted |
|---|---|---|
| Create a draft | 0/0 | 0/0 |
| Publish | 1/0 | 1/0 |
| Duplicate | 1/0 | 1/0 |
| Unpublish | 0/0 | 0/0 |
| Delete to trash | 0/1 | 0/1 |
| Undelete | 0/0 | 0/0 |
| Publish again | 1/0 | 1/0 |

MODX used Resource/Create (parent 0, template 1, web context, pagetitle
Field notes, alias field-notes, content sample), Publish, Duplicate,
Unpublish, Delete, Undelete and Publish. The original had ID 2. Duplicate
used name Trial copy, duplicate_children=0 and **published_mode=preserve**.
The new record, ID 3, was immediately published (1/0).

Terra used a demo installation, authenticated page save and batch commands,
and the reviewed grid copy with parent 1 and suffix -copy. Original ID 6
and copy ID 7 both kept the content. **The copy remained a draft** (0/0).
There is no equivalent preserve switch in this operation. This difference
helps avoid accidental publication but requires another action when publication
is desired. Parent identifiers and title handling also differ.

Run `python3 tests/manager_review.py` for the Terra side. This test does not
install MODX. No comparison of role matrices, child duplication, automatic
publication, manager layout, add-ons or performance is implied.
