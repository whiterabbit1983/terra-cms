"""Offline checks for parallel user docs. Translation quality still needs human review."""

import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
GUIDE = ROOT / "docs/guide"
LINK = re.compile(r"\[[^\]\n]+\]\(([^ )]+)\)")


def anchors(path):
    headings = re.findall(r"^#+ (.+)$", path.read_text(), re.MULTILINE)
    return {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}


def outline(path, reference=False):
    fence = None
    result = []
    for number, line in enumerate(path.read_text().splitlines(), 1):
        where = f"{path.relative_to(ROOT)}:{number}"
        if line.startswith("```"):
            fence = None if fence else line
            result.append(line)
            continue
        if fence:
            # Some examples use translated page titles and Markdown prose.
            if fence != "```markdown" and not reference:
                result.append(line)
            continue
        if not line.strip():
            continue
        marker = re.match(r"^(#+|\d+\.|-|\|)(?: |---)", line)
        shape = marker[1] if marker else "text"
        code = re.findall(r"`([^`]+)`", line) if not reference else []
        links = []
        for href in LINK.findall(line):
            parts = urlsplit(href)
            if not parts.scheme and not parts.netloc:
                target = (
                    (path.parent / unquote(parts.path)).resolve()
                    if parts.path
                    else path
                )
                assert target.is_relative_to(ROOT) and target.is_file(), (where, href)
                if parts.fragment:
                    assert unquote(parts.fragment) in anchors(target), (where, href)
            links.append(href.replace(".ru.md", ".md"))
        # Ignore URL fragments here; link targets are checked separately.
        numbers = re.findall(r"\d+", LINK.sub("", line)) if not reference else []
        result.append((shape, code, links, numbers))
    assert fence is None, f"Unclosed example: {path}"
    return result


def check_pair(path):
    translated = path.with_suffix(".ru.md")
    reference = path.name in {"features.md", "checklist.md"}
    if path.name == "checklist.md":
        sections = {"D": 21, "B": 7, "S": 10, "P": 7, "M": 10, "A": 7, "C": 153, "T": 9}
        expected = [
            f"{section}{n:03}" if section == "C" else f"{section}{n:02}"
            for section, count in sections.items()
            for n in range(1, count + 1)
        ]
        for checklist in (path, translated):
            ids = re.findall(
                r"^- \[ \] \*\*([A-Z]\d+)\*\* · \S", checklist.read_text(), re.MULTILINE
            )
            assert ids == expected, f"Unexpected manual check IDs: {checklist}"
    en, ru = (outline(p, reference) for p in (path, translated))
    assert len(en) == len(ru), (path, len(en), len(ru))
    for n, (left, right) in enumerate(zip(en, ru), 1):
        assert left == right, (path, n, left, right)


if __name__ == "__main__":
    pages = sorted(p for p in GUIDE.glob("*.md") if not p.name.endswith(".ru.md"))
    assert pages and len(list(GUIDE.glob("*.ru.md"))) == len(pages)
    for path in [
        ROOT / "README.md",
        ROOT / "docs/features.md",
        ROOT / "docs/readiness.md",
        ROOT / "docs/acceptance.md",
        ROOT / "docs/testing.md",
        ROOT / "docs/checklist.md",
        *pages,
    ]:
        check_pair(path)
    print(f"README, audit, acceptance, checklist, feature reference and {len(pages)} bilingual guide pages OK")
