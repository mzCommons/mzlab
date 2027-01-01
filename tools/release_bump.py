"""The files that carry the version of mzLab, written for a new one: changelog section, version files, Cargo.lock and the generated metadata.
Used by tools/release_auto.py, which has the command line; the files are those of tests/test_bump_rehearsal.py."""
from __future__ import annotations

import contextlib
import io
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import changelog_prs  # noqa: E402
import versione  # noqa: E402

# (file, pattern with the old version as {v}); each must match exactly once. The list follows VERSION_FILES of tests/test_bump_rehearsal.py.
PATTERNS = [
    ("Cargo.toml", r'(\[workspace\.package\][^\[]*?^version\s*=\s*"){v}(")'),
    ("crates/mzlab-desktop/tauri.conf.json", r'(^\s*"version":\s*"){v}(")'),
    ("CITATION.cff", r'(^version:\s*"){v}(")'),
    ("mzlab/__init__.py", r'(^__version__\s*=\s*"){v}(")'),
    ("pyproject.toml", r'(^version\s*=\s*"){v}(")'),
    ("mzlab/web/version.js", r'(^window\.MZLAB_VERSION\s*=\s*"){v}(")'),
    ("mzlab/web/version.js", r'(^window\.MZLAB_BUILD\s*=\s*"){v}(\+dev")'),
    ("mzlab/web/lr.js", r'(^const VERSION\s*=\s*"){v}(")'),
]
# a workspace crate in Cargo.lock: no `source` line (registry and git crates have one)
LOCK = r'(\[\[package\]\]\nname = "[^"]+"\nversion = "){v}("\n(?!source))'


def bump(root: Path, old: str, new: str, date: str) -> list[str]:
    """Rewrites the version files; returns the files changed. Raises ValueError when a pattern does not match once."""
    changed: list[str] = []
    for rel, pat in PATTERNS:
        p = root / rel
        text = p.read_text(encoding="utf-8")
        text, n = re.subn(pat.format(v=re.escape(old)), rf"\g<1>{new}\g<2>", text, flags=re.M | re.S)
        if n != 1:
            raise ValueError(f"{rel}: the version {old} matched {n} times, expected 1")
        p.write_text(text, encoding="utf-8")
        changed.append(rel)
    cff = root / "CITATION.cff"
    text, n = re.subn(r'^(date-released:\s*")[^"]*(")', rf"\g<1>{date}\g<2>", cff.read_text(encoding="utf-8"), flags=re.M)
    if n == 1:
        cff.write_text(text, encoding="utf-8")
    zen = root / ".zenodo.json"
    if zen.is_file() and '"version"' in zen.read_text(encoding="utf-8"):
        z = zen.read_text(encoding="utf-8")
        zen.write_text(re.sub(rf'("version":\s*"){re.escape(old)}(")', rf"\g<1>{new}\g<2>", z, count=1), encoding="utf-8")
        changed.append(".zenodo.json")
    for rel in ("Cargo.lock", "tools/banco_wasm/Cargo.lock"):
        lock = root / rel
        if not lock.is_file():
            continue
        text, n = re.subn(LOCK.format(v=re.escape(old)), rf"\g<1>{new}\g<2>", lock.read_text(encoding="utf-8"))
        if n:
            lock.write_text(text, encoding="utf-8")
            changed.append(rel)
    return sorted(set(changed))


def write(root: Path, new: str, date: str, source: list[str]) -> list[str]:
    """The bump of a tree: changelog section (`source`: arguments of changelog_prs.py), version files, the generated metadata. Returns the files."""
    old = versione.versioni(root)["Cargo.toml"]
    used = [f"{changelog_prs.FRAGMENTS}/{n}" for n in changelog_prs.read_fragments(root)]      # the section takes them and removes them
    with contextlib.redirect_stdout(io.StringIO()):      # it prints the whole section
        rc = changelog_prs.main(["--changelog", str(root / "CHANGELOG.md"), "--date", date, *source])
    if rc != 0:
        raise ValueError("tools/changelog_prs.py did not write the section")
    files = ["CHANGELOG.md", *used] + bump(root, old, new, date)
    meta = root / "tools/metadati_software.py"
    if meta.is_file():
        subprocess.run([sys.executable, str(meta)], check=True, cwd=root)
        files += ["codemeta.json", "docs/biotools.json"]
    return files
