"""Writes docs/agenti/mappa.md: one line per first-party source file (purpose + where its main functions start), grouped by folder.

    python3 tools/indice.py              # rewrite docs/agenti/mappa.md
    python3 tools/indice.py --verify  # exit 1 if a tracked source file is missing from the index or one has no folder group (CI); no files are written

The file is generated and NOT committed (.gitignore): it would conflict on every parallel merge.

Deterministic: only the tracked files and their text are read. The purpose is the first comment / docstring line of the file,
otherwise the file name. `definizioni()` is also used by tools/controlla.py (size limits)."""
from __future__ import annotations

import ast
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "agenti" / "mappa.md"
SKIP = ("vendor/", "ei-dati.js", "web/elements.js", "glossario-dati.js", "web/esempi/", "/target/", "docs/studies/")  # docs/studies/: study probes, not part of the program
DORMIENTI = {"mzlab/web/qaqc.js", "mzlab/web/qaqc-corpo.js", "mzlab/qaqc.py", "tests/test_qaqc.py", "tests_e2e/e2e_qaqc.py"}   # QA/QC: switched off by default, keep it
GROUPS = [  # (title, path prefix, one line per file?)
    ("Main page (`mzlab/web/`)", "mzlab/web/", True),
    ("Python (`mzlab/`)", "mzlab/", True),
    ("Rust, core (`crates/mzlab-core`)", "crates/mzlab-core/", True),
    ("Rust, libraries (`crates/mzlab-lib*`)", "crates/mzlab-lib", True),
    ("Rust, WASM and desktop (`crates/mzlab-wasm`, `crates/mzlab-desktop`)", "crates/", True),
    ("Tools (`tools/`)", "tools/", True),
    ("mzFinder (`TP_Mine/`)", "TP_Mine/", False),
    ("Graphical Flow (`flow/`)", "flow/", False),
    ("Public proxy of the assistant (`mzlab/proxy/`)", "mzlab/proxy/", True),
    ("Parser fuzzing (`tests/fuzz/`)", "tests/fuzz/", False),
    ("Test (`tests/`, `tests_e2e/`)", "tests", False),
    ("Independent checks (`docs/controlli/`)", "docs/controlli/", False),
    ("Documentation site (`docs/manual/`)", "docs/manual/", False),
    ("Public pages (`docs/public/`)", "docs/public/", False),
]
JS_DEF = re.compile(r"^( {0,2})(?:export\s+)?(?:async\s+)?(?:function\*?\s+([A-Za-z_$][\w$]*)|(?:const|let)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?(?:\([^)]*\)|[A-Za-z_$][\w$]*)\s*=>)")
RS_DEF = re.compile(r"^( {0,4})(?:pub(?:\([a-z]+\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+\S+\s+)?(fn|struct|enum|trait)\s+([A-Za-z_]\w*)")


def tracked() -> list[str]:
    out = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split("\n")
    return sorted(f for f in out if f.endswith((".js", ".py", ".rs")) and not any(k in f for k in SKIP))


def definizioni(path: str, text: str | None = None) -> list[tuple[str, int, int]]:
    """Top-level definitions of a file as (name, first line, length in lines), in file order."""
    if text is None:
        text = (ROOT / path).read_text(encoding="utf-8", errors="replace")
    lines = text.split("\n")
    found: list[tuple[str, int, int]] = []
    if path.endswith(".py"):
        try:
            tree = ast.parse(text)
        except SyntaxError:
            return []
        for n in tree.body:
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                found.append((n.name, n.lineno, (n.end_lineno or n.lineno) - n.lineno + 1))
        return found
    starts: list[tuple[str, int, int]] = []  # name, line, indent
    rx = RS_DEF if path.endswith(".rs") else JS_DEF
    for i, l in enumerate(lines, 1):
        m = rx.match(l)
        if not m:
            # an `impl` block ends the item before it (its methods are measured one by one)
            if rx is RS_DEF and l.startswith("impl"):
                starts.append(("", i, 0))
            continue
        name = m.group(3) if path.endswith(".rs") else (m.group(2) or m.group(3))
        starts.append((name, i, len(m.group(1))))
    for k, (name, i, ind) in enumerate(starts):
        end = len(lines)
        for name2, j, ind2 in starts[k + 1:]:
            if ind2 <= ind:
                end = j - 1
                break
        # drop trailing blank / closing lines shared with the next block
        while end > i and not lines[end - 1].strip():
            end -= 1
        if name:
            found.append((name, i, end - i + 1))
    return found


def scopo(path: str, text: str) -> str:
    """First comment / docstring line of the file; the file name when there is none."""
    if path.endswith(".py"):
        try:
            d = ast.get_docstring(ast.parse(text))
        except SyntaxError:
            d = None
        if d:
            return d.strip().split("\n")[0][:100]
    else:
        for l in text.split("\n")[:25]:
            s = l.strip()
            if s.startswith(("// @ts-check", "#!", '"use strict"', "'use strict'")) or not s:
                continue
            m = re.match(r"(?://!?|///|/\*\*?|\*)\s*(.*?)\s*(?:\*/)?$", s)
            if m and m.group(1) and not set(m.group(1)) <= set("-=*/ "):
                return m.group(1)[:100]
            break
    return "(" + Path(path).stem + ")"


def render() -> str:
    files = tracked()
    texts = {f: (ROOT / f).read_text(encoding="utf-8", errors="replace") for f in files}
    out = ["# Code map",
           "Generated by `python3 tools/indice.py` (do not edit by hand; the CI checks that it is up to date). One line per file: "
           "lines, purpose (first comment or docstring line), then `function:line` for the largest. To find your way: `grep -n` on the name, "
           "then read by ranges. Areas and area files: AGENTS.md", ""]
    used: set[str] = set()
    for title, prefix, per_file in GROUPS:
        sel = [f for f in files if f.startswith(prefix) and f not in used]
        if not sel:
            continue
        used.update(sel)
        out.append(f"## {title}")
        if per_file:
            for f in sel:
                t = texts[f]
                n = t.count("\n") + 1
                defs = definizioni(f, t)
                big = sorted(defs, key=lambda d: (-d[2], d[1]))[:5]
                big = sorted((d for d in big if d[2] >= 30), key=lambda d: d[1])
                tail = (" — " + ", ".join(f"{d[0]}:{d[1]}" for d in big)) if big else ""
                out.append(f"- `{f[len(prefix):] if f.startswith(prefix) and prefix != 'crates/mzlab-lib' else f}` ({n}) {scopo(f, t)}{tail}" + (" **[dormiente: QA/QC]**" if f in DORMIENTI else ""))
        else:
            dirs: dict[str, list[str]] = {}
            for f in sel:
                parts = f.split("/")
                dirs.setdefault("/".join(parts[:-1]) or ".", []).append(f)
            for d, fs in dirs.items():
                tot = sum(texts[f].count("\n") + 1 for f in fs)
                out.append(f"- `{d}/` — {len(fs)} file, {tot} righe: " + ", ".join(Path(f).stem for f in fs[:60]) + (" …" if len(fs) > 60 else ""))
        out.append("")
    return "\n".join(out).rstrip("\n") + "\n"


def main() -> int:
    text = render()
    if "--verify" in sys.argv:
        missing = [f for f in tracked() if not any(f.startswith(g[1]) for g in GROUPS)]
        if missing:
            print("files in no group of the index (add their folder to GROUPS in tools/indice.py):\n  " + "\n  ".join(missing[:20]))
            return 1
        print(f"index ok ({text.count(chr(10))} lines, {len(tracked())} files)")
        return 0
    OUT.write_text(text, encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)} ({text.count(chr(10))} lines)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
