"""Check the documentation split and embedded JavaScript locations."""

import json
import re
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
ru = json.loads((root / "resources/ru.json").read_text())
assert ru.keys() == dictionary.keys()
for f in [
    *(root / "resources/js/manager").glob("*.js"),
    *(
        root / f"resources/views/{view}.html"
        for view in ("login", "admin", "table", "tree", "sections", "elements")
    ),
]:
    asset = f.read_text()
    assert not re.search(
        "[а-яА-ЯёЁ]", asset.replace("абвгдеёжзийклмнопрстуфхцчшщъыьэюяіїєґ", "")
    ), f
    assert asset.count("@@") % 2 == 0
    for key in asset.split("@@")[1::2]:
        assert key in ru, (f, key)
for source, label in dictionary.items():
    for value in (label, ru[source]):
        assert value and not re.search(r"""[<>@&`'"/\\$\r\n]""", value), source
    assert source and label and not any("CYRILLIC" in name(c, "") for c in label), (
        source
    )
print("Documentation and script layout OK")
