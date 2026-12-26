"""Ecotoxicity was removed from mzLab for good (December 2026): no code, text or test brings it back (NO-ECOTOX-TEST).
The merge used to look for these words by hand in every pull request."""
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
WORDS = re.compile(r"ecotox|ecosar|aquatic hazard", re.I)
# History and references that name it without offering it
HISTORY = ("CHANGELOG.md", "docs/release/", "docs/agenti/wasm-caps-log", "docs/literature_cc/")
REFERENCE = {"tools/attributio_reference.py", "tests/test_no_ecotox.py"}


def found(path, text):
    return bool(WORDS.search(path) or WORDS.search(text)) and path not in REFERENCE and not path.startswith(HISTORY)


def test_no_ecotoxicity_in_the_repository():
    names = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout.decode("utf-8").split("\0")
    bad = []
    for name in filter(None, names):
        file = ROOT / name
        if name.startswith("mzlab/web/vendor/") or not file.is_file():
            continue
        if found(name, file.read_bytes().decode("utf-8", errors="ignore")):
            bad.append(name)
    assert not bad, f"ecotoxicity was removed from mzLab, do not add it again: {bad}"


def test_the_check_sees_a_new_file():
    assert found("mzlab/web/panel.js", "const t = 'Ecotoxicity';") and found("crates/x/src/ecotox.rs", "")
    assert not found("CHANGELOG.md", "Ecotoxicity removed") and not found("mzlab/web/panel.js", "toxic")
