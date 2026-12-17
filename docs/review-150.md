# Rehearsal: approve an article and move its section to another installation

Run `cargo build --locked && python3 tests/promotion.py` from the repository root.
The fixture creates separate source and destination installations with temporary
SQLite databases, independently generated credentials and random loopback ports.
It does not connect to a working installation.

## End-to-end result

1. An administrator creates a section, a lake article, a mirror, a redirect and
   a resource-valued TV. An editor subject to mandatory review submits new text
   and SEO. Anonymous visitors still see the original article until approval
   and explicit publication.
2. The editor cannot export the branch. An administrator exports four pages.
   After applying visitor restrictions to the section, exporting it again fails.
3. On the second site the first import fails because the TV is not configured.
   After configuring it, a reference to a destination resource outside the
   source bundle is rejected. Previewing a valid plan writes no resources.
   Changing the article invalidates confirmation; replay after commit also fails.
4. The approved transfer creates **unpublished** resources below page 2:

| Source ID | New ID | Destination | What was verified |
| --- | --- | --- | --- |
| 6 | 11 | /about/travel | TV targets 12; old translation association removed |
| 7 | 12 | /about/travel/lake | Reviewed body and SEO retained |
| 8 | 13 | /about/travel/alias | Mirror renders the reviewed article |
| 9 | 14 | /about/travel/go | HTTP 302 to /about/travel/lake |

5. The article returns 404 before explicit batch publication. After publication
   and a writer restart, the article, mirror, redirect and TV link resolve
   correctly. An unrelated destination page keeps its original content.

## Supporting checks

The [editorial test commands](review-135.md) now cover mandatory review,
multiple approval steps, route changes, notifications, conflicting leases,
presence and metadata. The editorial and content HTTP suites also ran against
separate disposable PostgreSQL databases. The cross-site fixture above used
SQLite, not a production database or a cross-engine restore.

The Firefox exercise includes comparing stored versions, a synthetic form-row
drag, previewing out-of-order CSV children, confirming a branch import under
another parent and reading an editorial notification. Node tests check line
comparison limits, CSV and static analysis. These are not exhaustive browser
compatibility tests.

## Operator checklist

- Export only reviewed branches. Unpublished text can be sensitive. The JSON
  bundle is not signed. Verify provenance and inspect the contents offline.
- Align templates, models and TV definitions first. Review the destination
  parent, inherited rights, settings, SEO canonical addresses, links in prose
  and media paths. Those are not automatically reconciled.
- Check every imported draft and preview the target site before publishing.
  Existing access policies and review states are not copied. The source
  remains unchanged; this is a copy, not a distributed move.
- This exercise measures Terra workflows only. It is not a new reference comparison.
