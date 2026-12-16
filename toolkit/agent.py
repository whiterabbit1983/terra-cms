from .registry import command


@command("whoami")
def identity(client):
    """Authenticated manager name and effective role."""
    return client.login()


@command("agent.create", "sensitive")
def create(client, name: str, role: str = "viewer", hours: int = 24):
    """Admin only. Returns a secret once; store it outside the checkout."""
    return client.post("action", action="agent", name=name, role=role, hours=hours)


@command("agent.revoke", "sensitive")
def revoke(client, name: str):
    """Revoke a dedicated account and all its sessions."""
    if not name.startswith("agent:"):
        raise ValueError("Supply the full agent: name")
    return client.post("action", action="revoke", name=name)
