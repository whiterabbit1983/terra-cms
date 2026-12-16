# Community accounts, intake and architecture

## A1 · Share immutable page records across working snapshots

A page is copy-on-write. Cloning the site copies references, not every title, source and field map. Mutating a shared page detaches its record. Serialization and value comparisons remain compatible. The writer still holds a full current site in memory. tests/table_scale.py also records cumulative Linux peak child RSS.

<!-- next -->
