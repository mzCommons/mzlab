#!/usr/bin/env python3
"""Release gate: refuses a new version while the maps and the guides disagree with the code. Runs only at release time (tools/versione.py --tag), never in the normal CI.

    python3 tools/gate_release.py            # all the checks for the version of Cargo.toml
    python3 tools/gate_release.py --root D   # same on another tree (tests)

Each check prints OK or FAIL with file:line and the remedy; exit 1 if any FAIL. Stdlib only. Rules: docs/agenti/release.md."""
from __future__ import annotations

import argparse
import glob
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import changelog_prs  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
NON_AREA_FILES = {"INDICE.md", "mappa.md"}  # The index itself and the generated code map.
INDEX_ROW_MAX = 300   # characters per row of docs/agenti/INDICE.md
SMALL_MINOR = 20       # an X.Y.0 with no more new functions than this needs no hand checklist (release_auto.py has the same number)
MAX_COMMITS = 150  # a graphify map older than this many commits on the touched folders is stale
Result = tuple[str, list[str]]  # (check name, problems "file:line: text -> remedy")


def _lines(path: Path) -> list[str]:
    return path.read_text(encoding="utf-8").splitlines() if path.is_file() else []


def step_ids(root: Path) -> list[str]:
    """Ids of every step/1 descriptor: `mzlab-cli flow steps --json` when the real tree has the binary, else the exported docs/schemi/steps*-1.json."""
    exe = shutil.which("mzlab-cli") if root == ROOT else None
    if exe:
        r = subprocess.run([exe, "flow", "steps", "--json"], capture_output=True, text=True)
        if r.returncode == 0:
            try:
                return [s["id"] for s in json.loads(r.stdout)]
            except (ValueError, KeyError, TypeError):
                pass
    ids: list[str] = []
    for f in sorted(glob.glob(str(root / "docs/schemi/steps*-1.json"))):
        ids += [s["id"] for s in json.loads(Path(f).read_text(encoding="utf-8"))]
    return ids


def check_steps(root: Path) -> Result:
    text = "".join(f.read_text(encoding="utf-8") for f in (root / "docs/agenti/cli.md", root / "docs/agenti/cli-passi.md") if f.is_file())
    ids = step_ids(root)
    if not ids:
        return "steps in cli.md", ["docs/schemi/steps-*-1.json:1: no step descriptor found -> export them (docs/agenti/rust-step.md)"]
    return "steps in cli.md", [
        f"docs/agenti/cli.md:1: step `{i}` has no row -> add a line in the area file (docs/agenti/cli.md)" for i in ids if i not in text
    ]


def check_area_files(root: Path) -> Result:
    cited = "".join(f.read_text(encoding="utf-8") for f in (root / "docs/agenti/INDICE.md",) if f.is_file())
    cited += "".join(p.read_text(encoding="utf-8") for p in (root / "docs/agenti/index").glob("*.md"))
    return "area files in docs/agenti/INDICE.md", [
        f"docs/agenti/INDICE.md:1: docs/agenti/{p.name} is not cited -> add it to the row of its area"
        for p in sorted((root / "docs/agenti").glob("*.md"))
        if p.name not in NON_AREA_FILES and p.name not in cited
    ]


def check_index_rows(root: Path) -> Result:
    """INDICE.md: one row per area file (second cell is exactly one `docs/agenti/<file>.md`), rows sorted by file name, each at most 300 characters."""
    f = root / "docs/agenti/INDICE.md"
    errors: list[str] = []
    names: list[str] = []
    for n, line in enumerate(f.read_text(encoding="utf-8").splitlines() if f.is_file() else [], 1):
        cells = line.split("|")
        if not line.startswith("|") or len(cells) < 4 or "docs/agenti/" not in cells[-2]:
            continue
        m = re.fullmatch(r"\s*`docs/agenti/([\w.-]+\.md)`\s*", cells[-2])
        if not m:
            errors.append(f"docs/agenti/INDICE.md:{n}: the second cell must be exactly one `docs/agenti/<file>.md` -> one row per area file")
            continue
        names.append(m.group(1))
        if len(line) > INDEX_ROW_MAX:
            errors.append(f"docs/agenti/INDICE.md:{n}: row of {m.group(1)} has {len(line)} characters (max {INDEX_ROW_MAX}) -> shorten it")
        if len(names) > 1 and names[-1] <= names[-2]:
            errors.append(f"docs/agenti/INDICE.md:{n}: {names[-1]} is not after {names[-2]} -> rows are sorted by file name, one per file")
    for part in sorted((f.parent / "index").glob("*.md")):
        row = part.read_text(encoding="utf-8").removesuffix("\n")
        target = f.parent / part.name
        shape = r"\| [^|\n]+ \| `docs/agenti/" + re.escape(part.name) + r"` \|"
        if not re.fullmatch(shape, row) or len(row) > INDEX_ROW_MAX or part.name in names or not target.is_file() or part.name in NON_AREA_FILES:
            errors.append(f"{part.relative_to(root)}:1: expected one unique row for {part.name}, at most {INDEX_ROW_MAX} characters")
    return "one sorted row per area file in INDICE.md", errors


def known_commands(root: Path) -> set[str]:
    lib = root / "crates/mzlab-cli/src/lib.rs"
    if not lib.is_file():
        return set()
    src = lib.read_text(encoding="utf-8")
    plain = re.search(r"const PLAIN: \[&str; \d+\] = \[([^\]]*)\]", src)
    words = set(re.findall(r'Some\("([a-z][a-z-]*)"\)', src)) | set(re.findall(r'"([a-z][a-z-]*)"', plain.group(1) if plain else ""))
    # the command table: every word of every `Entry::new("group sub ...", ...)` name
    for f in sorted((root / "crates/mzlab-cli/src/cmd").glob("*.rs")):
        for name in re.findall(r'Entry::new\(\s*"([a-z -]+)"', f.read_text(encoding="utf-8")):
            words.update(name.split())
    return words


def check_guides(root: Path) -> Result:
    known = known_commands(root)
    bad: list[str] = []
    if not known:
        return "commands in for-agents.md", []
    for rel in ("docs/agenti/for-agents.md",):
        for n, line in enumerate(_lines(root / rel), 1):
            for a, b in re.findall(r"mzlab-cli ([a-z][a-z-]*)(?: ([a-z][a-z-]*))?", line):
                if a not in known:
                    bad.append(f"{rel}:{n}: `mzlab-cli {a}` does not exist -> fix the guide or the command")
                elif a == "flow" and b and b not in known and not b.isupper():
                    bad.append(f"{rel}:{n}: `mzlab-cli flow {b}` does not exist -> fix the guide or the command")
    return "commands in for-agents.md", bad


def check_readme(root: Path) -> Result:
    bad = []
    for c in sorted((root / "crates").glob("*/")):
        if not c.is_dir() or c.name == "vendor":
            continue
        names = [p for p in c.iterdir() if p.name.lower() in ("readme.md", "leggimi.md")]
        if not any(p.read_text(encoding="utf-8").strip() for p in names):
            bad.append(f"{c.relative_to(root)}/README.md:1: missing or empty -> write 3-5 lines: what the crate does and who uses it")
    return "README of every crate", bad


def check_map(root: Path) -> Result:
    bad = []
    if root == ROOT:
        r = subprocess.run([sys.executable, "tools/indice.py", "--verify"], cwd=root, capture_output=True, text=True)
        if r.returncode != 0:
            bad.append("tools/indice.py:1: the code map misses files -> python3 tools/indice.py")
        gx = root / "graphify-out"
        stamp = max((p.stat().st_mtime for p in gx.rglob("*") if p.is_file()), default=0) if gx.is_dir() else 0
        if stamp:
            g = subprocess.run(["git", "rev-list", "--count", f"--since={int(stamp)}", "HEAD", "--", "crates", "mzlab", "tools"], cwd=root, capture_output=True, text=True)
            if g.returncode == 0 and g.stdout.strip().isdigit() and int(g.stdout) > MAX_COMMITS:
                bad.append(f"graphify-out:1: map older than {MAX_COMMITS} commits on crates/ mzlab/ tools/ -> graphify update .")
    return "code map", bad


def version_of(root: Path) -> str:
    m = re.search(r"\[workspace\.package\][^\[]*?^version\s*=\s*\"([^\"]+)\"", (root / "Cargo.toml").read_text(encoding="utf-8"), re.M | re.S)
    return m.group(1) if m else ""


def is_minor(v: str) -> bool:
    """Hand checklist only for X.Y.0 (minor and major); patch releases pass on the automatic checks."""
    return bool(re.match(r"^\d+\.\d+\.0$", v))


def added_in(root: Path, v: str) -> int:
    """New functions of a version: the lines under «### Added» of its changelog section."""
    kind, here, n = "", False, 0
    for ln in _lines(root / "CHANGELOG.md"):
        if ln.startswith("## "):
            here = ln.startswith(f"## [{v}]")
        elif ln.startswith("### "):
            kind = ln[4:].strip()
        elif here and kind == "Added" and ln.startswith("- "):
            n += 1
    return n


def check_checklist(root: Path, version: str | None = None) -> Result:
    v = version or version_of(root)
    if not is_minor(v):
        return "release checklist: skipped (patch release)", []
    if not (root / f"docs/release/CHECKLIST-v{v}.md").is_file():
        added = added_in(root, v)
        if 0 < added <= SMALL_MINOR:
            return f"release checklist: skipped (small release, {added} new functions)", []
    rel = f"docs/release/CHECKLIST-v{v}.md"
    lines = _lines(root / rel)
    if not lines:
        return "release checklist", [f"{rel}:1: missing -> cp docs/release/CHECKLIST-TEMPLATE.md {rel} and tick every box"]
    bad = [f"{rel}:{n}: open box -> do it, then tick it: {l.strip()[:80]}" for n, l in enumerate(lines, 1) if re.match(r"\s*[-*] \[ \]", l)]
    if not any(re.match(r"\s*[-*] \[[xX]\]", l) for l in lines):
        bad.append(f"{rel}:1: no ticked box -> the file is not a checklist")
    return "release checklist", bad


def check_versions(root: Path, version: str | None = None) -> Result:
    """Template item «Versions»: Cargo.toml, tauri.conf.json, CITATION.cff, .zenodo.json agree (tools/versione.py)."""
    if not (root / "crates/mzlab-desktop/tauri.conf.json").is_file():
        return "versions agree", []
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import versione
    return "versions agree", [f"Cargo.toml:1: {e} -> python3 tools/versione.py" for e in versione.controlla(root)]


def check_changelog(root: Path, version: str | None = None) -> Result:
    """Template item «Release notes»: CHANGELOG.md has the section for the version, no Unreleased text left and no file in changelog.d."""
    path = root / "CHANGELOG.md"
    if not path.is_file():
        return "changelog section", []
    v = version or version_of(root)
    lines = _lines(path)
    bad = []
    if not any(l.startswith(f"## [{v}]") for l in lines):
        bad.append(f"CHANGELOG.md:1: no section '## [{v}]' -> move the Unreleased entries there")
    for n, l in enumerate(lines, 1):
        if re.match(r"^## \[Unreleased\]", l, re.I):
            tail = []
            for m in lines[n:]:
                if m.startswith("## "):
                    break
                tail.append(m)
            if any(t.strip() for t in tail):
                bad.append(f"CHANGELOG.md:{n}: Unreleased still has entries -> move them under [{v}]")
    bad += [f"{changelog_prs.FRAGMENTS}/{p.name}:1: not in CHANGELOG.md yet -> python3 tools/changelog_prs.py"
            for p in sorted((root / changelog_prs.FRAGMENTS).glob("*.md")) if changelog_prs.is_fragment(p.name)]
    return "changelog section", bad


CHECKS = (check_steps, check_area_files, check_index_rows, check_guides, check_readme, check_map, check_versions, check_changelog, check_checklist)

VERSIONED = (check_checklist, check_versions, check_changelog)


def run(root: Path = ROOT, version: str | None = None, out=print) -> int:
    failed = 0
    for fn in CHECKS:
        name, problems = fn(root, version) if fn in VERSIONED else fn(root)
        out(f"{'FAIL' if problems else 'OK  '} {name}")
        for p in problems:
            out(f"       {p}")
        failed += bool(problems)
    return 1 if failed else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--root", type=Path, default=ROOT)
    ap.add_argument("--version", help="version checked (default: Cargo.toml); the hand checklist is required only for X.Y.0")
    a = ap.parse_args(argv)
    return run(a.root.resolve(), a.version)


if __name__ == "__main__":
    sys.exit(main())
