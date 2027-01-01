#!/usr/bin/env python3
"""The longer text of a PR for CHANGELOG.md goes in a file of its own, docs/release/changelog.d/<branch>.md, never in CHANGELOG.md:
two PRs that add lines there conflict, and every merge then restarts the CI of the others. The release moves the files into CHANGELOG.md.

    python3 tools/changelog_fragment.py "Fixed: ..." ["Added: ..."]   # write the entries to the file of this branch
    python3 tools/changelog_fragment.py --check                       # the step of tools/pre_pr.py

Only for a text longer than the `## Changelog` line of the PR body, which every PR still carries; the file replaces that line in the release notes.
Exit codes: 0 ok, 1 something to correct (said on stderr), 2 usage. Stdlib only."""
from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import agent_checkpoint  # noqa: E402
import changelog_prs  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
FOLDER = changelog_prs.FRAGMENTS
EDIT = "MZLAB_CHANGELOG_EDIT"


def git(root: Path, *args: str) -> str | None:
    """The output of a git command, or None when it fails (no base in a shallow clone, a file that did not exist)."""
    r = subprocess.run(["git", "-c", "core.quotepath=off", *args], cwd=root, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return r.stdout if r.returncode == 0 else None


def base_of(root: Path) -> str | None:
    out = git(root, "merge-base", agent_checkpoint.base_ref(root), "HEAD")
    return out.strip() if out else None


def file_for(root: Path, branch: str) -> Path:
    """The file of this branch; a name already on main holds the text of a merged PR, so the next free one."""
    slug = re.sub(r"[^A-Za-z0-9._-]+", "-", branch).strip("-.") or "change"
    base = base_of(root)
    for name in (f"{slug}.md", *(f"{slug}-{n}.md" for n in range(2, 100))):
        if base is None or git(root, "cat-file", "-e", f"{base}:{FOLDER}/{name}") is None:
            return root / FOLDER / name
    raise ValueError(f"no free name for {slug} in {FOLDER}")


def add(root: Path, branch: str, entries: list[str]) -> Path:
    changelog_prs.fragment_entries("\n".join(entries), "new")      # a wrong form is refused before anything is written
    path = file_for(root, branch)
    path.parent.mkdir(parents=True, exist_ok=True)
    held = path.read_text(encoding="utf-8") if path.is_file() else ""
    path.write_text(held + "".join(f"{e.strip()}\n" for e in entries), encoding="utf-8", newline="\n")
    return path


def bullets(text: str) -> int:
    """How many entries «Unreleased» holds."""
    m = re.search(r"^## \[Unreleased\][^\n]*\n(.*?)(?=^## \[|\Z)", text, re.M | re.S)
    return len(re.findall(r"^[-*] ", m.group(1), re.M)) if m else 0


def started_with_the_folder(root: Path, base: str) -> bool:
    """False for a branch opened before changelog.d existed, also after it merged main: its CHANGELOG.md line stays as it is."""
    own = (git(root, "rev-list", "--first-parent", "--reverse", f"{base}..HEAD") or "").split()
    return git(root, "cat-file", "-e", f"{own[0] + '^' if own else 'HEAD'}:{FOLDER}/README.md") is not None


def problems(root: Path, env=os.environ) -> list[str]:
    try:
        changelog_prs.read_fragments(root)
    except ValueError as e:
        return [str(e)]
    base = base_of(root)
    branch = (git(root, "branch", "--show-current") or "").strip()
    if base is None or branch.startswith("release/"):      # a release moves the files into CHANGELOG.md
        return []
    bad = []
    if not env.get(EDIT):
        for line in (git(root, "diff", "--name-status", "--no-renames", base, "--", FOLDER) or "").splitlines():
            status, _, path = line.partition("\t")
            if status in ("M", "D") and changelog_prs.is_fragment(Path(path).name):
                bad.append(f"{path}: it holds the text of a merged PR. Restore it (git checkout {base[:12]} -- {path}) and write yours with "
                           f"`python3 tools/changelog_fragment.py \"Fixed: ...\"`. To correct its wording on purpose, set {EDIT}=1.")
    old = git(root, "show", f"{base}:CHANGELOG.md")
    now = (root / "CHANGELOG.md").read_text(encoding="utf-8") if (root / "CHANGELOG.md").is_file() else ""
    if old is not None and bullets(now) > bullets(old) and started_with_the_folder(root, base):
        bad.append("CHANGELOG.md: do not add lines under «Unreleased», they conflict with every other PR. The `## Changelog` line of the PR body is enough; "
                   f"for a longer text run `python3 tools/changelog_fragment.py \"Added: ...\"`. Then: git checkout {base[:12]} -- CHANGELOG.md")
    return bad


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("entries", nargs="*", metavar="'Kind: text'", help="Added: ..., Changed: ... or Fixed: ...")
    ap.add_argument("--check", action="store_true", help="the files are readable and CHANGELOG.md was not edited")
    ap.add_argument("--root", type=Path, default=ROOT)
    a = ap.parse_args(argv)
    if a.check == bool(a.entries):
        ap.error("give the entries, or --check")
    if a.check:
        bad = problems(a.root)
        for b in bad:
            print("CHANGELOG:", b, file=sys.stderr)
        return 1 if bad else 0
    branch = (git(a.root, "branch", "--show-current") or "").strip()
    try:
        path = add(a.root, branch, a.entries)
    except ValueError as e:
        print("ERROR", e, file=sys.stderr)
        return 1
    print(path.relative_to(a.root).as_posix())
    return 0


if __name__ == "__main__":
    sys.exit(main())
