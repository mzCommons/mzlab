"""List every tracked file that mentions a path before it is moved or renamed, grouped by kind, so the move PR can update all of them.
Report only: it changes no file (tools/layout_move.py plans and rehearses the move itself). Run it before `git mv`, and again with --check after the edits (only history files may remain).

    python3 tools/path_refs.py tests_e2e                 # counts per group
    python3 tools/path_refs.py normative --files         # also one line per file with its hit count
    python3 tools/path_refs.py TP_Mine --lines --json    # every hit as JSON (file, line, text)
"""
import argparse
import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# first match wins; the last group takes the rest
GROUPS = [
    ("workflows", re.compile(r"^\.github/")),
    ("agent rules", re.compile(r"^AGENTS\.md$|^\.claude/|^docs/agenti/")),
    ("project config", re.compile(r"^(Cargo\.toml|pyproject\.toml|mzlab/tsconfig\.json|\.cargo/.*|crates/rustfmt\.toml|\.gitignore|\.gitattributes|\.coderabbit\.yaml)$")),
    ("release notes (history, keep)", re.compile(r"^CHANGELOG\.md$|^docs/release/")),
    ("tools", re.compile(r"^tools/")),
    ("tests", re.compile(r"^(tests|tests_e2e|fuzz)/")),
    ("crates", re.compile(r"^crates/")),
    ("web and modules", re.compile(r"^(mzlab|flow|TP_Mine|proxy)/")),
    ("docs", re.compile(r"^(docs/|README\.md$|[A-Z-]+\.(md|txt)$)")),
]


def group_of(path):
    return next((name for name, rx in GROUPS if rx.search(path)), "other")


def hits(old, word=False):
    """(file, line number, text) of every tracked text line that contains `old`, outside `old` itself.
    A directory name counts only as a path (`old/`, or quoted) unless `word` is set: `flow` and `proxy` are also plain words."""
    pat = re.escape(old.rstrip("/"))
    # a path is a hit when it is not part of a longer name (tests_e2e_old/ is not tests_e2e/)
    # `../` before it is still the path itself: include_str!("../../../flow/x"), join("../../tests_e2e")
    before = r"(^|[^A-Za-z0-9_/-]|\.\./)"
    if word or "." in old:
        rx = before + pat + r"($|[^A-Za-z0-9_])"
    else:
        rx = before + pat + r"(/|\\)|[\"'`]" + pat + r"[\"'`]"
    out = subprocess.run(["git", "grep", "-n", "-I", "-E", rx], cwd=ROOT, capture_output=True, text=True)
    own = old.rstrip("/") + "/"
    for line in out.stdout.splitlines():
        path, num, text = line.split(":", 2)
        if path != old and not path.startswith(own):
            yield path, int(num), text.strip()[:160]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("path", help="the path to be moved, as written in the repository (for example tests_e2e)")
    ap.add_argument("--word", action="store_true", help="also count the bare name, not only `name/` or a quoted name (for unique names such as TP_Mine)")
    ap.add_argument("--files", action="store_true", help="one line per file with its hit count")
    ap.add_argument("--lines", action="store_true", help="every hit with its line number")
    ap.add_argument("--json", action="store_true", help="machine output on stdout")
    ap.add_argument("--check", action="store_true", help="exit 1 while any hit remains (for the move PR, after the edits)")
    args = ap.parse_args(argv)
    found = list(hits(args.path, args.word))
    by_group = defaultdict(lambda: defaultdict(list))
    for path, num, text in found:
        by_group[group_of(path)][path].append((num, text))
    if args.json:
        rows = [{"group": g, "file": f, "line": n, "text": t} for g, files in by_group.items() for f, h in files.items() for n, t in h]
        print(json.dumps({"path": args.path, "files": sum(len(v) for v in by_group.values()), "hits": len(found), "rows": rows}, indent=1))
        return 1 if (args.check and found) else 0
    print(f"{args.path}: {len(found)} hits in {sum(len(v) for v in by_group.values())} files (outside the path itself)")
    for name in [g for g, _ in GROUPS] + ["other"]:
        files = by_group.get(name)
        if not files:
            continue
        print(f"  {name}: {len(files)} files, {sum(len(h) for h in files.values())} hits")
        for f, h in sorted(files.items()) if (args.files or args.lines) else []:
            print(f"    {f} ({len(h)})")
            for n, t in h if args.lines else []:
                print(f"      {n}: {t}")
    return 1 if (args.check and found) else 0


if __name__ == "__main__":
    sys.exit(main())
