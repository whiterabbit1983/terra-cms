from .media import endpoint

endpoint("package.list", "packages")
endpoint("repository.catalog", "packages")
endpoint("repository.select", "packages", "digest", "sensitive")
endpoint("repository.resolve", "packages", "digest ?approval", "sensitive")
endpoint("package.install", "packages", "package:o", "sensitive")
endpoint("package.enable", "packages", "name enabled:b", "sensitive")
endpoint("package.upgrade", "packages", "digests:a ?approval", "sensitive")
endpoint("package.rollback", "packages", "name", "sensitive")
endpoint("package.rollback_group", "packages", "names:a ?approval", "sensitive")
endpoint("package.remove", "packages", "name", "sensitive")
endpoint(
    "package.provision",
    "packages/provision",
    "name version:i ?approval ?update:b",
    "sensitive",
    False,
)
endpoint("extension.sections", "action")
endpoint("extension.section", "action", "name query ?commit ?values:o", "sensitive")
endpoint("extension.suggestions", "action", "title content")
