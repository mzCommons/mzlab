"""Every command mzLab shows by name is named in docs/manual/: the check of DOCS-COVERAGE-CHECK.

The names are the `cmd.<id>.name` keys of mzlab/web/lang/en/commands.js. A command whose toolbar item carries `feature: "X"` is skipped while
`X` is off by default in mzlab/web/features.js (the same switch the interface reads), so a dormant tool needs no page. `gaps()` lists the
names no page contains (case ignored, a trailing ellipsis dropped); the tests and `build_manual.py --check` fail on any.
"""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab" / "web"
NAME = re.compile(r'"cmd\.([A-Za-z0-9_.]+)\.name":\s*"([^"]*)"')
ITEM = re.compile(r'\{\s*id:\s*"([A-Za-z0-9_.]+)"[^\n]*?\bfeature:\s*"([A-Za-z]+)"')


def dormant_features(features_js: str) -> set:
    """The switches that are off unless a developer turns them on: `name: on("name")` in features.js."""
    return set(re.findall(r'\b([A-Za-z]+):\s*on\("[^"]*"\)', features_js))


def commands(commands_js: str, barra_js: str, features_js: str) -> list:
    """The `(id, name)` of the commands the interface shows."""
    off = dormant_features(features_js)
    hidden = {i for i, f in ITEM.findall(barra_js) if f in off}
    return [(i, n) for i, n in NAME.findall(commands_js) if i not in hidden]


def gaps(pages_text: str, commands_js=None, barra_js=None, features_js=None) -> list:
    """The `(id, name)` no page names."""
    read = lambda name, given: given if given is not None else (WEB / name).read_text(encoding="utf-8")
    items = commands(read("lang/en/commands.js", commands_js), read("barra.js", barra_js), read("features.js", features_js))
    low = pages_text.lower()
    return [(i, n) for i, n in items if n.lower().rstrip("….").strip() not in low]


def pages_text() -> str:
    return "\n".join(p.read_text(encoding="utf-8") for p in sorted((ROOT / "docs" / "manual").rglob("*.md")))
