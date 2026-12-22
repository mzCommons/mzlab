"""Plans the move of one repository folder and, with --apply, does the mechanical part: `git mv` plus the references that surely name the folder.
A reference is `sure` when the word after `OLD/` is a real child of the folder (`flow/lazy/x.js`, `../../flow/js`) or when OLD is joined to a path (`ROOT / "flow"`).
Everything else that looks like it (`normative/1` is a format name, `flow/line` a route, "flow" a command) is listed for review and never edited.
Files inside the folder that climb out of it (`../..`, `parents[1]`) are listed too: a move to another depth breaks them. History files are left alone.

    python3 tools/layout_move.py normative data/regulatory            # counts per group; nothing is written
    python3 tools/layout_move.py normative data/regulatory --review   # the lines a person must read
    python3 tools/layout_move.py normative data/regulatory --apply    # git mv + sure edits, in a clean checkout (rehearse in a `git worktree`)
Exit codes: 0 done, 2 wrong arguments or a checkout that is not clean.
"""
import argparse
import json
import os
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import path_refs  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
HISTORY = re.compile(r"^CHANGELOG\.md$|^docs/release/")
CLIMB = re.compile(r"(?<![.\w])\.\.(?:/\.\.)*(?=[/\"'`;)\s]|$)(?:[\"'], ?[\"']\.\.(?=[\"']))*|parents\[\d+\]|(?:\.parent\b){2,}")
JOINED = re.compile(r"""(?:(?:\b[A-Z][A-Z_]*|\.parent|parents\[\d+\]) /|["']\.\.["'],|\)\),) ["']$""")      # `ROOT / "`, `join(here, "..", "`; never `"static" / "`


def git(*args, root=ROOT):
    return subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, check=True).stdout


def children(old, root=ROOT):
    """First path components under `old`, as tracked."""
    return {p[len(old) + 1:].split("/", 1)[0] for p in git("ls-files", "-z", "--", old, root=root).split("\0") if p}


def reference_rx(old):
    """`OLD` as a whole path component at the start of a path, with any `../` before it; `static/OLD/` and `api/OLD/` are other places."""
    return re.compile(r"(?:(?<![\w.-])(?P<up>/?(?:\.\./)+)|(?<![\w./-])(?:\./)?)(?P<old>" + re.escape(old) + r")(?:/(?P<child>[\w.-]*)|(?=[\"'`]))")


def classify(line, m, old, kids, path, root=ROOT):
    """`sure` or `review` for one match in one line."""
    before = line[:m.start("old")]
    if m["up"]:
        # from the file, or from its crate (concat!(env!("CARGO_MANIFEST_DIR"), "/../../...")): one of the two must reach the folder
        crate = "/".join(path.split("/")[:2])
        up = m["up"].lstrip("/")
        if old not in (os.path.normpath(f"{base}/{up}{old}") for base in (os.path.dirname(path), crate)):
            return "review"
    if m["child"]:
        return "sure" if m["child"].rstrip(".") in kids else "review"
    if m["child"] is None:
        # a bare name counts only as a whole quoted word: "db normative" is a command
        return "sure" if m["up"] or JOINED.search(before) else "review" if before[-1:] in "\"'`" and before else None
    return "review"


def scan(old, root=ROOT):
    """Yields (path, line number, text, [(match, class)]) for every tracked text line with a reference, history files left out."""
    kids, rx = children(old, root), reference_rx(old)
    out = subprocess.run(["git", "grep", "-lIzF", "-e", old], cwd=root, capture_output=True, text=True).stdout
    for path in sorted(p for p in out.split("\0") if p and not HISTORY.match(p)):
        for n, line in enumerate((root / path).read_bytes().decode("utf-8", "surrogateescape").split("\n"), 1):
            found = [(m, c) for m in rx.finditer(line) if (c := classify(line, m, old, kids, path, root))]
            if found:
                yield path, n, line, found


def climbers(old, root=ROOT):
    """(path, line number, text) inside `old` for the lines that climb out of the folder by a relative path."""
    out = subprocess.run(["git", "grep", "-nIE", r"\.\.|parents\[|\.parent\.parent", "--", old], cwd=root, capture_output=True, text=True).stdout
    for row in out.splitlines():
        path, n, text = row.split(":", 2)
        depth = path.count("/") - old.count("/")      # 1 for a file directly in the folder
        for m in CLIMB.finditer(text):
            tok = m[0]
            up = int(tok[8:-1]) if tok.startswith("parents") else tok.count(".parent") - 1 if ".parent" in tok else tok.count("..")
            if up >= depth:
                yield path, int(n), text.strip()
                break


def plan(old, new, root=ROOT):
    rows = {"sure": [], "review": []}
    for path, n, line, found in scan(old, root):
        for _, c in found:
            rows[c].append((path, n, line.strip()[:200]))
    deeper = new.count("/") != old.count("/")
    return {"old": old, "new": new, "moved_files": len([p for p in git("ls-files", "--", old, root=root).splitlines() if p]),
            "sure": rows["sure"], "review": rows["review"], "climb": [(p, n, t[:200]) for p, n, t in climbers(old, root)] if deeper else []}


def apply(old, new, root=ROOT):
    """Rewrites the sure references, then moves the folder. Returns the number of edits."""
    edits = Counter()
    by_file = {}
    for path, n, _, found in scan(old, root):
        by_file.setdefault(path, {})[n] = [m for m, c in found if c == "sure"]
    for path, lines in by_file.items():
        text = (root / path).read_bytes().decode("utf-8", "surrogateescape").split("\n")
        for n, matches in lines.items():
            for m in reversed(matches):
                at = m.start("old")
                text[n - 1] = text[n - 1][:at] + new + text[n - 1][at + len(old):]
                edits[path] += 1
        if edits[path]:
            (root / path).write_bytes("\n".join(text).encode("utf-8", "surrogateescape"))
    (root / new).parent.mkdir(parents=True, exist_ok=True)
    git("mv", old, new, root=root)
    return edits


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("old", help="the folder to move, as written in the repository")
    ap.add_argument("new", help="where it goes")
    ap.add_argument("--review", action="store_true", help="print the lines to read by hand and the lines that climb out of the folder")
    ap.add_argument("--json", action="store_true", help="the whole plan as JSON on stdout")
    ap.add_argument("--apply", action="store_true", help="edit the sure references and `git mv` the folder")
    a = ap.parse_args(argv)
    old, new = a.old.strip("/"), a.new.strip("/")
    if not (ROOT / old).is_dir() or (ROOT / new).exists():
        print(f"{old} must be a folder and {new} must not exist", file=sys.stderr)
        return 2
    if a.apply and git("status", "--porcelain", "--untracked-files=no").strip():
        print("the checkout has changes: commit them or use a fresh `git worktree`", file=sys.stderr)
        return 2
    p = plan(old, new)
    if a.json:
        print(json.dumps(p, indent=1))
    else:
        print(f"{old} -> {new}: {p['moved_files']} files move")
        for kind in ("sure", "review", "climb"):
            groups = Counter(path_refs.group_of(f) for f, _, _ in p[kind])
            print(f"  {kind}: {len(p[kind])} in {len({f for f, _, _ in p[kind]})} files" + "".join(f"; {g} {n}" for g, n in groups.most_common()))
            for f, n, t in p[kind] if a.review and kind != "sure" else []:
                print(f"    {f}:{n}: {t}")
    if a.apply:
        edits = apply(old, new)
        print(f"moved; {sum(edits.values())} references edited in {len(edits)} files", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
