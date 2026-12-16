# Server resource workspace

## 271 · Page resource summaries without loading the full workspace

Open /admin?table from the tree or full manager. POST /admin/v1/table accepts optional version, offset and limit (1–100, default 25). It uses the role and revision tree index. Counts exclude restricted rows and trash; no body or TV maps are returned. Reload after a 409.

## 272 · Intersect server filters for parent, template, menu and publication

filter.parent is a direct parent (0 for root). filter.template matches exactly. Optional menu and published booleans test stored flags, not effective public visibility. The default listing borrows the cached positions without copying them.

## 273 · Sort server rows by two ordered columns before pagination

filter.sort accepts up to two distinct keys: id, title, slug, template, parent and published. Prefix minus for descending order. Binary string ordering, then ascending ID for ties. Omit keys to retain tree order.

<!-- next -->
