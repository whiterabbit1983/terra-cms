# Manager workspace: stages 166–180

The eight HTML views in `resources/views/` embed matching stylesheets from
`resources/css/`. The full manager assembles the modules in
`resources/js/manager/`; the visitor form uses `resources/js/public/`.
Edit these source files, then rebuild. They are not served from storage.
See `src/interface.rs` for manager assembly, `src/public.rs` for public
delivery and `src/site/team.rs` for account preferences.

## Reproduction

Use a debug build and the Firefox setup in [review 135](review-135.md).
Tests create their own temporary installations. Never pass a live database
to a test. For PostgreSQL use a separate empty disposable database per suite.

```sh
cargo build --locked
python3 tests/layout.py
python3 tests/editorial.py
python3 tests/browser.py --workspace
python3 tests/browser.py
python3 tests/browser.py --builder
python3 tests/studio.py
```

- **Layout:** the English README links to the Russian guide, contains no
  Cyrillic, and interface assets are not loose scripts or root HTML files.
- **Identity:** two accounts do not share manager settings or target lists.
  The HTTP check rejects invalid layouts, non-admin element references,
  oversized sets and history writes without opt-in. It revokes a test account
  and checks that a replacement under the same name starts without the
  previous preferences or favorites. Do not recycle account names in production.
- **Firefox:** switch language twice, reload the dark theme, change the panel
  position and width, collapse and restore, navigate by keyboard, search for
  the chunks command, pin a source and tool, enable and clear recent history.
  Check the document width before and after navigation at 390, 320 and 768
  CSS pixels and return to a 1150-pixel desktop layout.
- **Scope:** these are Terra tests, not a new reference comparison, native-device
  test or full accessibility review. Some dense panels scroll internally.
  English covers core controls; the stored site language is independent.
  The lightweight editors do not inherit all full-workspace settings.

## Account data

POST `/admin/desk` uses the normal session and CSRF checks. The `read` and
`save` actions accept a group: `open` (default), `favorites` or `recent`.
Each group is limited to 16 references. The `prefer` action takes an
`attribute` and allowlisted `choice` (language, theme, layout, sidebar or
recent). Preference changes are independent of site publication and version
history. Lists use last-write-wins semantics across browsers. Saving tabs
or bookmarks does not save document changes.
