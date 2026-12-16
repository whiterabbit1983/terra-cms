# Server resource workspace

## 271 · Page resource summaries without loading the full workspace

Open /admin?table from the tree or full manager. POST /admin/v1/table accepts optional version, offset and limit (1–100, default 25). It uses the role and revision tree index. Counts exclude restricted rows and trash; no body or TV maps are returned. Reload after a 409.

<!-- next -->
