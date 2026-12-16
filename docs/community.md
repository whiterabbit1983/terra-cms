# Community accounts, intake and architecture

## A1 · Share immutable page records across working snapshots

A page is copy-on-write. Cloning the site copies references, not every title, source and field map. Mutating a shared page detaches its record. Serialization and value comparisons remain compatible. The writer still holds a full current site in memory. tests/table_scale.py also records cumulative Linux peak child RSS.

## A2 · Reuse route and link tables when visibility and paths are unchanged

The commit path checks IDs and order, parent, slug, domain, format, suffix, resource targets, publication flags and windows, audiences and contexts before sharing derived routes and stable links. Other lookup caches remain snapshot scoped.

<!-- next -->
