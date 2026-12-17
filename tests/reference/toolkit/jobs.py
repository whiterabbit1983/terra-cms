from .media import endpoint
from .registry import command

endpoint("cache.clear", "action", effect="write")
endpoint("job.list", "jobs")
endpoint("job.schedule", "jobs", "kind due:i period:i", "sensitive")
endpoint("job.cancel", "jobs", "id", "sensitive")
endpoint("job.retry", "jobs", "id", "sensitive")
endpoint(
    "table.list", "v1/table", "?filter:o ?version:i ?offset:i ?limit:i", action=False
)
endpoint("table.view", "v1/views", "slot:i ?filter:o ?clear:b", "write", False)
endpoint("table.save", "v1/document", "version:i id:i patch:o", "write", False)
for kind in ("references", "descendants", "incoming"):
    endpoint("tree." + kind, "v1/" + kind, "version:i id:i ?offset:i", action=False)


@command("search.pages")
def search(
    client,
    q: str,
    limit: int = 20,
    offset: int = 0,
    body: bool = False,
    version: int | None = None,
):
    """Search via the manager table, optionally including bodies."""
    return client.post(
        "v1/table",
        filter={"q": q, "body": body},
        limit=limit,
        offset=offset,
        version=version,
    )


@command("index.status")
def index(client):
    return client.post("action", action="dashboard")["search_index"]
