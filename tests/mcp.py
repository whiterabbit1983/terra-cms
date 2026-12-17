"""Exercise the stdio boundary, including denial before dispatch."""

import json
import subprocess
from pathlib import Path

TERRA = Path(__file__).resolve().parents[1] / "target/debug/terra-cms"


def call(name, **arguments):
    return {
        "method": "tools/call",
        "params": {"name": "terra_" + name.replace(".", "_"), "arguments": arguments},
    }


def session(ops, allow="", **kw):
    req = [
        {"method": "initialize", "params": {"protocolVersion": "2025-03-26"}},
        {"method": "notifications/initialized"},
        {"method": "tools/list"},
        *ops,
    ]
    wire = "".join(
        json.dumps({"jsonrpc": "2.0", **({"id": i} if i != 1 else {}), **data}) + "\n"
        for i, data in enumerate(req)
    )
    lines = subprocess.check_output(
        [TERRA, "mcp", "serve", "--allow", allow],
        text=True,
        input=wire,
        timeout=40,
        **kw,
    ).splitlines()
    out = [json.loads(line) for line in lines]
    assert [row["id"] for row in out] == [0, 2, *range(3, len(req))]
    assert out[0]["result"]["protocolVersion"] == "2025-03-26"
    return {t["name"]: t for t in out[1]["result"]["tools"]}, out[2:]


def data(row):
    result = row["result"]
    assert not result["isError"], row
    return json.loads(result["content"][0]["text"])


if __name__ == "__main__":
    tools, rows = session(
        [
            call("draft.create"),
            call("apply"),
            call("audit.list"),
            call("page.get", id=True),
        ]
    )
    assert all(t["annotations"]["readOnlyHint"] for t in tools.values())
    assert all(x["error"]["code"] == -32602 for x in rows[:3])
    assert rows[-1]["result"]["isError"]
    assert len(tools) == 14
    tools, _ = session(
        [],
        "doctor,index.status,job.list,diagnostic.list,audit.list,policy.inspect,draft.edit,draft.create",
    )
    assert len(tools) == 22
    assert {
        name for name, t in tools.items() if not t["annotations"]["readOnlyHint"]
    } == {"terra_draft_edit", "terra_draft_create"}
    for t in tools.values():
        schema = t["inputSchema"]
        assert schema["additionalProperties"] is False
        assert (
            not {"file", "directory", "output", "confirm", "remote"}
            & schema["properties"].keys()
        )
    _, attempts = session([call("draft.edit") for _ in range(21)], "draft.edit")
    assert all(r["result"]["isError"] for r in attempts)
    assert "allowance spent" in attempts[-1]["result"]["content"][0]["text"]
    assert tools["terra_doctor"]["annotations"]["readOnlyHint"]
    assert not tools["terra_draft_edit"]["annotations"]["readOnlyHint"]
    print("MCP negotiation, discovery, validation and isolation OK")
