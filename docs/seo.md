# Resource properties, addresses and discovery

The manager stores page presentation properties in the existing seo object so that working copies, form locks, revisions, optimistic edits and restricted-page masking continue to cover the values. New properties are omitted at their defaults.

## 226 · Add long titles, resource descriptions and introductions

Use [[*longtitle]], [[*description]] and [[*introtext]] (256/500/2000 characters). Resource description uses seo.summary, separate from the SEO meta description. Existing field values take precedence. No automatic HTML or tag evaluation.

## 227 · Separate navigation labels from page titles

Optional seo.menutitle (128 characters) replaces the label in flat and nested Menu, falling back to the page title. Nested menu chunks can read [[+pagetitle]] separately. This changes neither breadcrumbs nor the page title.

<!-- next -->
