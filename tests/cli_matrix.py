"""Inventory server routes, not UI gestures. Fail on unreviewed route drift."""

import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def routes():
    for path in sorted((ROOT / "src").rglob("*.rs")):
        for verb, url in re.findall(
            r'\br\.(get|post)\("(/admin[^"]*)"', path.read_text()
        ):
            yield verb.upper(), url, path.relative_to(ROOT)


# Representative operations. /resources and /v1/pages share write_resources.
COMMANDS = dict(
    line.split()
    for line in """
site site.snapshot
v1/blocks/{id} block.schema
v1/pages page.list
v1/pages/{id} page.get
v1/tree tree.show
v1/tree-actions/{id} tree.actions
action staff.list
audit audit.list
comments comment.list
components theme.gallery
deliveries delivery.list
desk desk.read
diagnostics diagnostic.list
downloads download.list
drafts draft.list
editorial review.read
element source.read
files files.list
inbox submission.list
jobs job.list
media media.folders
notices notice.list
packages package.list
packages/provision package.provision
preflight site.validate
preview site.preview
registration registration.list
resources page.update
sessions session.list
staff staff.inspect
team team.status
v1/branches tree.export
v1/composition section.composition
v1/config config.patch
v1/descendants tree.descendants
v1/document table.save
v1/elements template.get
v1/grid bulk.plan
v1/incoming tree.incoming
v1/plan plan
v1/proof page.preview
v1/queue bulk.apply
v1/references tree.references
v1/shared section.replace
v1/table table.list
v1/tasks bulk.tasks
v1/transfer config.export
v1/trash trash.list
v1/views table.view
visitors visitor.list
""".strip().splitlines()
)


def matrix():
    yield "# Manager transport inventory"
    yield ""
    yield "One row per route, not per action. JSON operations share the server permission and validation layer. Browser login, session management and HTML are not generic agent tools. Body commands may have multiple variants; route coverage is not semantic parity."
    yield ""
    yield "| Method | Route | Interface | Source |"
    yield "|---|---|---|---|"
    for method, url, path in sorted(routes()):
        mode = "manager"
        if url == "/admin":
            mode = "browser"
        elif url.split("/")[-1] in {"login", "logout", "session", "password", "reset"}:
            mode = "identity"
        if mode == "manager":
            mode = COMMANDS[url.removeprefix("/admin/")]
            if method == "POST":
                mode = {
                    "/admin/site": "context.set",
                    "/admin/v1/pages": "page.update",
                }.get(url, mode)
        yield f"| {method} | `{url}` | {mode} | `{path}` |"


if __name__ == "__main__":
    assert (ROOT / "docs/cli-matrix.md").read_text() == "\n".join(matrix()) + "\n"
    names = json.loads(
        subprocess.check_output([ROOT / "target/debug/terra-cms", "commands", "--json"])
    )["data"]
    assert set(COMMANDS.values()) | {"context.set", "page.update"} <= set(names)
    print(len(list(routes())), "manager routes inventoried")
