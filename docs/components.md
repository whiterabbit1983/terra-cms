# Components and themes

Use trusted administrator-reviewed sources only. Installing a WebAssembly package, enabling it and applying its optional site definitions are separate operations. Test on a disposable installation before deploying.

## 181 · Version component bundles and bind approval to the site revision

Omitting format preserves legacy serialization. Format 2 adds an optional description (1024 bytes). Unknown formats fail. The 64 item and 256000 byte limits remain. Approval is specific to the installed manifest and current site revision.

## 182 · Provision typed template variables with templates and chunks

Format 2 accepts variables keyed by TV name. The same site validation as manual editing applies. Existing keys abort the entire operation.

## 183 · Install document models and typed setting definitions atomically

Models reference existing or bundled templates and TVs. Typed preferences use settings and setting_specs. Named extension handlers require separately enabled guests.

## 184 · Create nested unpublished example documents from reviewed bundles

Format 2 examples are ordered parent-first. Parent 0 selects home; otherwise use a previous example's one-based position. At most 32 documents with fresh IDs, no menu, publication, schedules or resource TVs. Only compatible declared fields are accepted.

## 185 · Preview an ordered component inventory and inspect source before approval

Choose Install elements in the package list. Check the names and draft titles, then expand the source disclosure. Text-only display does not execute the submitted markup. Closing the review does not install site data.

## 186 · Report collisions and unsatisfied guest requirements before provisioning

The review returns conflicts including exact existing keys, missing or incompatible enabled requirements and validation failures. The server repeats checks on confirmation. This does not discover arbitrary embedded links.

## 187 · Guard reviewed component updates against local edits

Update mode compares each incoming definition with the previous installed manifest, not a claim of ownership. Existing keys must match the old values; newly introduced keys must be absent. File bindings block writes. Omitted definitions and all existing example pages are left alone. No automatic baseline beyond one package generation.

## 188 · Protect package removal against disabled dependents and assigned handlers

Removal checks all installed manifests, model handlers and custom TV validators under the writer and package locks. Resolve a cycle by replacing a disabled manifest first. Package state and rollback manifest are removed, not previously applied website components. Literal calls in templates require manual review.

## 189 · Export and import selected site components without executable guests

In Extensions choose component exchange. POST /admin/components export takes version and 1–64 unique keys such as chunks:Card. Select dependencies explicitly. Export skips no selected key silently. Import format 2 as administrator, inspect contents and confirm. These are unsigned trusted files, not installable guest binaries. No file bindings, scripts, accounts or automatic page export.

## 190 · Register revisioned website themes backed by stored templates

A themes map assigns up to 32 short names to stored templates. Export the theme key and its template and chunks together. Installation adds a registry entry without reassigning any document. A template used by a theme cannot be deleted or bound to a file.

## 191 · Preview registered themes on a chosen page inside a sandbox

Extensions → Website themes renders a proposed template change on one saved HTML document without a model. The real renderer validates the candidate and returns HTML for a scriptless sandbox. External images and styles can still be fetched. This is not a public revision.

## 192 · Switch selected document templates through a versioned activation plan

Enter 1–256 distinct document IDs. Preview uses its own single ID. Activation lists changed IDs, titles, publication flags and old/new templates. Confirmation immediately affects published documents through the ordinary commit path. Model documents and non-HTML resources are excluded. TV data stays stored but may no longer be displayed.

## 193 · Ship Folio, Orbit and Grove as self-contained theme bundles

Each resources/themes JSON file contains one responsive template, style chunk, editable brand setting and registry entry. Import via component exchange. The themes display title and body, not arbitrary TV or form layouts. No external fonts, scripts or images are required.

## 194 · Browse bundled themes and extension releases in filterable card grids

Extensions → Website themes provides local theme cards and reviewed installation. Cards are style samples; use the actual page preview after installation. The separate extension grid retains repository labels, dependency plans and digest confirmation. Neither search filter grants any new access.

## 195 · Rehearse installation, updates, removal and switching

### Try it in the manager

1. In a clean full editor open **Расширения → Темы сайта**. Filter the cards by name. Review the definitions before installing a theme.
2. Enter the ID of an ordinary saved HTML document and click **Предпросмотр**. For the standard demo, use 1.
3. Enter the IDs to change, for example `1,2`. Choose **План переключения**. Verify the list in the plan itself, including publication states, before confirming. Reopen the plan after changing the selection.
4. To apply another look repeat with another theme. To return to a non-theme template use the normal page editor. The theme registry does not record previous assignments.
5. For your own design use **Обмен компонентами**. Pick components to export. To register a theme include a `themes` map as in the examples below. Never import untrusted markup.

[Folio](../resources/themes/Folio.json) · [Orbit](../resources/themes/Orbit.json) · [Grove](../resources/themes/Grove.json)

### Standalone file example

```json
{
  "format": 2,
  "description": "Small course site",
  "templates": {"Course": "<!doctype html><title>[[*title]]</title><h1>[[*title]]</h1>[[*content]]<p>[[*fee]]</p>"},
  "themes": {"Course": "Course"},
  "variables": {"fee": {"template": "Course", "kind": "number", "fallback": "", "options": []}},
  "models": {"Lesson": {"label": "Lesson", "template": "Course", "required": ["fee"]}},
  "examples": [{"title":"Pottery","slug":"pottery","template":"Course","model":"Lesson","fields":{"fee":"20"}}]
}
```

As a guest manifest, put these definitions under `bundle` before signing. As a standalone component file, import the JSON object directly. Application of definitions can affect live pages through shared values; unpublished examples are not a staging area for configuration.

### Repeatable checks

Build the example guest and debug binary, then run in an isolated environment:

```sh
./extensions/build.sh
cargo build --locked
python3 tests/components.py
python3 tests/browser.py --themes
```

The HTTP test exercises package validation, dependency failures, a successful component update, protection for a locally changed chunk, removal with retained definitions, invalid approvals, editor denials, draft visibility, exports, multiple theme switches and restart. For PostgreSQL use only a disposable empty database via `TERRA_TEST_DATABASE_URL`. The [Firefox harness](review-180.md) filters cards, installs two themes, checks sandboxed source, verifies that preview has not switched the public page and then confirms activation.

These are Terra checks on temporary installations. They do not compare a live reference marketplace or test arbitrary third-party themes.
