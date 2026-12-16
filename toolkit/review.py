from .registry import command


@command("review.read")
def read(client, page: int):
    return client.post("editorial", action="read", page=page)


@command("review.save", "write")
def save(
    client,
    page: int,
    base: str,
    title: str,
    content: str,
    token: str = "",
    fields: dict | None = None,
    seo: dict | None = None,
):
    """Use live.base and the current draft token from review.read."""
    return client.post(
        "editorial",
        action="save",
        page=page,
        base=base,
        title=title,
        content=content,
        token=token,
        fields=fields,
        seo=seo,
    )


def register(action):
    @command(
        "review." + action,
        "sensitive" if action in ("discard", "publish", "approve") else "write",
        "Editorial transition: " + action,
    )
    def transition(
        client, page: int, token: str, message: str = "", assignee: str = ""
    ):
        return client.post(
            "editorial",
            action=action,
            page=page,
            token=token,
            message=message,
            assignee=assignee,
        )


for verb in ("assign", "note", "submit", "approve", "return", "discard", "publish"):
    register(verb)


@command("review.rollback", "write")
def rollback(client, page: int, base: str, revision: int):
    return client.post(
        "editorial", action="rollback", page=page, base=base, revision=revision
    )
