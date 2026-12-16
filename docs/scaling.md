# Incremental operations

## 331 · Resolve only the authorized document for local writer edits

A lazy writer reads the selected source after access and revision checks. The local transaction preserves all other immutable references. Structural saves and subscribed whole-site save hooks still load a full snapshot. tests/locality.py temporarily breaks an unrelated body, observes a failed full read and successful independent edit, then repairs the fixture and checks both documents after restart.

<!-- next -->
