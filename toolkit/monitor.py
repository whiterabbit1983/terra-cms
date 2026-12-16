import requests

from .errors import Failure, http_error
from .media import endpoint
from .registry import command

endpoint(
    "audit.list",
    "audit",
    "?actor ?text ?category ?outcome ?before:i ?from:i ?until:i",
    action=False,
)
endpoint("diagnostic.list", "diagnostics")
endpoint("diagnostic.resolve", "diagnostics", "id hits:i", "sensitive")
endpoint("dashboard.summary", "action", action="dashboard")


@command("doctor")
def doctor(client):
    """Check remote readiness without a manager credential."""
    target = client.target()
    try:
        r = client.http.get(
            target["url"] + "/account/ready", timeout=6, allow_redirects=False
        )
    except requests.RequestException:
        raise Failure("NETWORK_ERROR", "Readiness unavailable") from None
    if r.status_code != 204:
        raise http_error(r.status_code)
    return {"ready": True, "role": r.headers.get("x-terra-role")}
