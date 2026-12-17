from .maps import section
from .registry import command

section("tv", "variables")
section("model", "models")


@command("tv.assign", "write")
def assign(
    client,
    version: int,
    ids: list,
    name: str,
    value: str | None = None,
    reset: bool = False,
):
    """Empty text overrides; reset removes the page value."""
    if reset == (value is not None):
        raise ValueError("Set --value or --reset")
    return client.post(
        "v1/pages",
        action="tv",
        version=version,
        ids=ids,
        name=name,
        value=value,
        reset=reset,
    )
