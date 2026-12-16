from .registry import command
from .pages import update


@command("schedule.calendar")
def calendar(client, start: int, until: int):
    """Publication calendar, UNIX timestamps, up to 31 days."""
    return client.post(
        "editorial", action="calendar", page=1, until=until, **{"from": start}
    )


@command("schedule.publish", "sensitive")
def publish(client, page: int, token: str, due: int):
    return client.post("editorial", action="schedule", page=page, token=token, due=due)


@command("schedule.cancel", "sensitive")
def cancel(client, page: int, token: str):
    return client.post("editorial", action="cancel", page=page, token=token)


@command("schedule.window", "write")
def window(client, id: int, version: int, start: int, end: int):
    return update(client, id, version, {"start": start, "end": end})
