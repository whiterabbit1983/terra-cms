"""Inventory server routes, not UI gestures. Fail on unreviewed route drift."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def routes():
    for path in sorted((ROOT / "src").rglob("*.rs")):
        for verb, url in re.findall(r'\br\.(get|post)\("(/admin[^"]*)"', path.read_text()):
            yield verb.upper(), url, path.relative_to(ROOT)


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
        yield f"| {method} | `{url}` | {mode} | `{path}` |"


if __name__ == "__main__":
    assert (ROOT / "docs/cli-matrix.md").read_text() == "\n".join(matrix()) + "\n"
    print(len(list(routes())), "manager routes inventoried")
