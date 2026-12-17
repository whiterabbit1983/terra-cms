"""Check compatibility of command discovery. Does not claim behavioral parity."""

import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def commands(path):
    report = json.loads(
        subprocess.check_output([ROOT / path, "capabilities", "--json"], timeout=30)
    )
    items = report["data"]["commands"]
    by_name = {op["name"]: op for op in items}
    assert len(items) == len(by_name)
    return by_name


legacy = commands("tests/reference/terra")
current = commands("target/debug/terra-cms")
assert len(legacy) == 328 and legacy.keys() <= current.keys()
for name, op in legacy.items():
    new = current[name]
    assert new["effect"] == op["effect"], name
    before = op["inputSchema"]
    after = new["inputSchema"]
    assert before["required"] == after["required"], name
    assert not after["additionalProperties"], name
    for key, prop in before["properties"].items():
        assert after["properties"][key] == prop, (name, key)
print(
    f"{len(legacy)} legacy schemas retained; {len(current) - len(legacy)} native additions"
)
