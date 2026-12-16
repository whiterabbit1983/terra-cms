from .maps import section
from .registry import command

section("policy", "policies", dict, "sensitive")
section("group", "groups", list, "sensitive")
section("denial", "object_denials", dict, "sensitive")
section("category_access", "category_access", dict, "sensitive")
section("category", "categories", str)
section("category_parent", "category_parents", str)


@command("policy.inspect")
def inspect(client, role: str, page: int):
    """Ask the manager for the effective page rights, not just role grants."""
    return client.post("staff", action="inspect", page=page, role=role)
