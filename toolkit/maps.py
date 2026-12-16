from .pages import check, get, update
from .registry import command


def section(name, key, kind=dict, effect="write"):
    @command(name + ".list", description="List keys in " + key)
    def listing(client):
        site = client.get("site")
        return {"version": site["version"], "keys": sorted(site.get(key, {}))}

    @command(name + ".get", description="Read one entry in " + key)
    def read(client, name: str):
        site = client.get("site")
        return {"version": site["version"], "value": site[key][name]}

    @command(
        name + ".set",
        effect,
        "Replace one entry in " + key + " at the expected version",
    )
    def put(client, name: str, version: int, value: kind):
        site = client.get("site")
        check(site["version"], version)
        site.setdefault(key, {})[name] = value
        return client.post("site", **site)

    @command(name + ".delete", "sensitive", "Remove one entry in " + key)
    def delete(client, name: str, version: int):
        site = client.get("site")
        check(site["version"], version)
        del site[key][name]
        return client.post("site", **site)


section("context", "contexts")
section("context_settings", "context_settings")
section("dictionary", "dictionaries")


@command("translation.link", "write")
def link(client, id: int, version: int, lang: str, group: str):
    """Set language and translation group; empty group unlinks."""
    page = get(client, id)
    check(page["version"], version)
    fields = page["page"]["fields"]
    if group:
        fields["translation"] = group
    else:
        fields.pop("translation", None)
    return update(client, id, version, {"lang": lang, "fields": fields})
