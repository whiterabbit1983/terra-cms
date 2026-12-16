import json
import sys

from .registry import command, commands, execute


@command("schema")
def schema(client, name: str):
    """Describe parameters and required keys of one command."""
    if name not in commands:
        raise ValueError("Unknown schema")
    op = commands[name]
    return {
        "name": name,
        "description": op.description,
        "effect": op.effect,
        "inputSchema": {
            "type": "object",
            "properties": op.fields,
            "required": op.required,
            "additionalProperties": False,
        },
    }


@command("capabilities")
def capabilities(client):
    """Local client features, not a grant of server permissions."""
    return {
        "protocol": 1,
        "commands": [schema(client, name) for name in sorted(commands)],
    }


# Import each provider to register its command schemas and handlers.
from . import (  # noqa: F401
    agent,
    apply,
    assets,
    blocks,
    brief,
    bulk,
    changes,
    checkpoints,
    elements,
    fields,
    files,
    forms,
    inbox,
    jobs,
    manual,
    maps,
    mcp,
    media,
    monitor,
    offline,
    packages,
    pages,
    plans,
    policies,
    preview,
    project,
    pull,
    rebase,
    remote,
    review,
    revision,
    schedule,
    scripts,
    sections,
    seo,
    settings,
    staff,
    summary,
    themes,
    trash,
    tree,
    visitors,
)

# feature modules


@command("commands")
def inventory(client):
    """List command names."""
    return sorted(commands)


def take(args, flag):
    if flag in args:
        idx = args.index(flag)
        if idx + 1 >= len(args):
            raise ValueError("Missing value for " + flag)
        value = args[idx + 1]
        del args[idx : idx + 2]
        return value


def parse(args):
    raw = take(args, "--input")
    values = json.loads(sys.stdin.read() if raw == "-" else raw) if raw else {}
    if not isinstance(values, dict):
        raise TypeError("Expected an object")
    if not args or args[0] in ("--help", "-h"):
        return "commands", {}
    name = args.pop(0)
    if name not in commands and args and not args[0].startswith("--"):
        name += "." + args.pop(0)
    if name not in commands:
        raise ValueError("Unknown command: " + name)
    op = commands[name]
    while args:
        arg = args.pop(0)
        if arg.startswith("--"):
            key = arg[2:].replace("-", "_")
            if key not in op.fields or key in values:
                raise ValueError("Unknown or duplicate argument: " + arg)
            if op.fields[key]["type"] == "boolean" and (
                not args or args[0].startswith("--")
            ):
                values[key] = True
                continue
            if not args:
                raise ValueError("Missing value for " + arg)
            arg = args.pop(0)
        else:
            key = next((k for k in op.required if k not in values), None)
            if key is None:
                raise ValueError("Unexpected positional argument")
        values[key] = arg if op.fields[key]["type"] == "string" else json.loads(arg)
    return name, values


def main():
    args = sys.argv[1:]
    machine = "--json" in args
    if machine:
        args.remove("--json")
    try:
        confirm = "--confirm" in args
        if confirm:
            args.remove("--confirm")
        client = remote.Client(take(args, "--remote"), confirm)
        name, values = parse(args)
        data = execute(client, name, values)
        if name == "mcp.serve":
            return
        result = {"ok": True, "data": data, "meta": {"format": 1}}
    except (
        ValueError,
        KeyError,
        OSError,
        TypeError,
        RuntimeError,
        IndexError,
        AttributeError,
    ) as error:
        result = {
            "ok": False,
            "error": {
                "code": getattr(error, "code", "INVALID_INPUT"),
                "message": str(error),
                "retryable": False,
            },
        }
    print(
        json.dumps(
            result, ensure_ascii=False, indent=None if machine else 2, allow_nan=False
        )
    )
    if not result["ok"]:
        raise SystemExit(2)
