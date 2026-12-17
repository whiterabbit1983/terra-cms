from .maps import section
from .media import endpoint

section("form", "webforms")
section("editor_form", "forms")
endpoint("component.export", "components", "version:i keys:a")
endpoint("component.import", "components", "version:i bundle:o ?approval", "sensitive")
endpoint("config.export", "v1/transfer", action="export")
endpoint("config.merge", "v1/transfer", "version:i bundle:o ?approval", "sensitive")
endpoint("config.patch", "v1/config", "version:i changes:a", "sensitive", False)
