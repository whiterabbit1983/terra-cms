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

<!-- next -->
