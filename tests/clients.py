"""Verify generated configs with the real executable, without external agents or models."""

import json
import os
import subprocess
import tempfile
import tomllib
from pathlib import Path
from replica import ROOT

binary = ROOT / "target/debug/terra-cms"
with tempfile.TemporaryDirectory() as tmp:
    env = {
        "PATH": tmp,
        "HOME": tmp,
        "LANG": "C.UTF-8",
        "TERRA_TOKEN": "DO_NOT_EXPORT_THIS",
    }

    def run(*args):
        return json.loads(
            subprocess.check_output(
                [binary, *args, "--json"], env=env, cwd=tmp, timeout=30
            )
        )["data"]

    catalog = run("agent", "list")
    names = [*catalog["project"], *catalog["import"]]
    result = run("new", "multi", "--agent", ",".join(names + ["codex"]))
    assert len(result["integrations"]) == len(names)
    for entry in result["integrations"]:
        raw = (Path(tmp) / entry["path"]).read_text()
        assert "--local" in raw and "TERRA_TOKEN" not in raw
        if entry["client"] == "codex":
            tomllib.loads(raw)
        else:
            json.loads(raw)
        assert entry["import_required"] == (entry["client"] in catalog["import"])
    invalid = subprocess.run(
        [binary, "new", "bad", "--agent", "claude,invalid"],
        env=env,
        cwd=tmp,
        capture_output=True,
        check=False,
    )
    assert invalid.returncode and not (Path(tmp) / "bad").exists()
    assert "integrations" not in run("new", "project space")
    run("checkpoint", "save", "local", "Check draft", "--directory", "project space")
    state = run("checkpoint", "resume", "local", "--directory", "project space")
    assert not state["local_changed"] and state["server_changed"] is None
    for client in ["claude", "codex", "cursor", "cline", "pi", "mcp"]:
        cfg = run("agent", "setup", client, "--directory", "project space")
        raw = (Path(tmp) / cfg["path"]).read_text()
        assert env["TERRA_TOKEN"] not in raw
        spec = (
            tomllib.loads(raw)["mcp_servers"]["terra"]
            if client == "codex"
            else json.loads(raw)["mcpServers"]["terra"]
        )

        def call(name, **args):
            return {
                "method": "tools/call",
                "params": {"name": "terra_" + name, "arguments": args},
            }

        req = [
            {"method": "initialize"},
            {"method": "notifications/initialized"},
            {"method": "tools/list"},
            call("validate"),
            call("status", directory=tmp),
            call("apply"),
        ]
        wire = "".join(
            json.dumps({"jsonrpc": "2.0", **({"id": i} if i != 1 else {}), **data})
            + "\n"
            for i, data in enumerate(req)
        )
        result = subprocess.check_output(
            [spec["command"], *spec["args"]],
            text=True,
            input=wire,
            cwd=tmp,
            env=env,
            timeout=30,
        )
        rows = list(map(json.loads, result.splitlines()))
        assert "terra_whoami" not in {t["name"] for t in rows[1]["result"]["tools"]}
        assert not rows[2]["result"]["isError"]
        assert rows[3]["result"]["isError"] and rows[4]["error"]["code"] == -32602
        assert all(t["annotations"]["readOnlyHint"] for t in rows[1]["result"]["tools"])
    print(
        f"{len(names)} adapters generated, six MCP configurations launched without credentials"
    )
