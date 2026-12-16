"""Check the documentation split and embedded JavaScript locations."""

import json
from pathlib import Path
from unicodedata import name

root = Path(__file__).resolve().parents[1]
english = (root / "README.md").read_text(encoding="utf-8")
russian = (root / "README.ru.md").read_text(encoding="utf-8")
assert "(README.ru.md)" in english and "(README.md)" in russian
assert not any("CYRILLIC" in name(c, "") for c in english)
assert any("CYRILLIC" in name(c, "") for c in russian)
assert not [p for p in root.iterdir() if p.suffix in {".js", ".mjs", ".cjs"}]
assert (root / "resources/js/manager/tools.js").is_file()
assert (root / "resources/js/public/submit.js").is_file()
assert not list(root.glob("*.html"))
for view in [
    "account",
    "admin",
    "elements",
    "login",
    "mfa",
    "recovery",
    "sections",
    "tree",
    "table",
]:
    assert (root / "resources/views" / f"{view}.html").is_file()
    assert "__STYLE__" in (root / "resources/views" / f"{view}.html").read_text()
    assert (root / "resources/css" / f"{view}.css").stat().st_size
assert not list(root.glob("*.css"))
embedded = "\n".join(p.read_text() for p in (root / "src").rglob("*.rs"))
for pattern in ("views/*.html", "css/*.css", "js/*/*.js"):
    for path in (root / "resources").glob(pattern):
        assert str(path.relative_to(root)) in embedded, path
dictionary = json.loads((root / "resources/en.json").read_text())
for source, label in dictionary.items():
    assert source and label and not any("CYRILLIC" in name(c, "") for c in label), (
        source
    )
print("Documentation and script layout OK")
