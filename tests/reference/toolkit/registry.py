"""One source of truth for dispatch, help, JSON schema and MCP."""

import inspect
from dataclasses import dataclass
from typing import get_args

commands = {}


@dataclass
class Operation:
    name: str
    run: object
    effect: str
    description: str
    fields: dict
    required: list


def command(name, effect="read", description=""):
    def register(func):
        fields, required = {}, []
        for arg in list(inspect.signature(func).parameters.values())[1:]:
            field = {
                "type": {
                    str: "string",
                    int: "integer",
                    bool: "boolean",
                    list: "array",
                    dict: "object",
                }[
                    next(
                        (t for t in get_args(arg.annotation) if t is not type(None)),
                        arg.annotation,
                    )
                ]
            }
            if arg.default is inspect.Parameter.empty:
                required.append(arg.name)
            elif arg.default is not None:
                field["default"] = arg.default
            fields[arg.name] = field
        if name in commands:
            raise ValueError(f"duplicate operation {name}")
        commands[name] = Operation(
            name, func, effect, description or func.__doc__ or name, fields, required
        )
        return func

    return register


def execute(client, name, args):
    if name not in commands:
        raise ValueError("Unknown command: " + name)
    op = commands[name]
    if (
        not isinstance(args, dict)
        or set(args) - op.fields.keys()
        or set(op.required) - args.keys()
    ):
        raise ValueError("Check arguments with terra schema " + name)
    for k, v in args.items():
        kind = op.fields[k]["type"]
        if (
            type(v)
            is not {
                "string": str,
                "integer": int,
                "boolean": bool,
                "array": list,
                "object": dict,
            }[kind]
        ):
            raise ValueError(f"{k} must be {kind}")
    if op.effect in ("write", "sensitive"):
        client.bound = client.target()
        if not client.confirm and (
            op.effect == "sensitive" or client.bound["production"]
        ):
            from .errors import Failure

            raise Failure("CONFIRM_REQUIRED", "Review the target and use --confirm")
    client.operation = name
    return op.run(client, **args)
