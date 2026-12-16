from .maps import section
from .registry import command
from .pages import version

section("setting", "settings", str, "sensitive")
section("setting_spec", "setting_specs", dict, "sensitive")
section("crop_preset", "crop_presets", list)
section("binding", "element_files", str, "sensitive")


@command("site.info")
def info(client):
    """Report the bound manager, server and revision without content."""
    return {"version": version(client), "user": client.user, "url": client.bound["url"]}


@command("site.snapshot")
def snapshot(client):
    """Fetch the manager-visible site. Not a complete backup."""
    return client.get("site")
