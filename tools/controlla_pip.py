#!/usr/bin/env python3
"""Fails when a workflow that builds or publishes release output installs a Python package without hashes.

Release workflows: release.yml and every workflow it calls (`uses: ./.github/workflows/X.yml`). In them every `pip install`
must read `--require-hashes -r` one of the files of LOCKED (security study C4, docs/agenti/study-security.md). Standard library only.

    python3 tools/controlla_pip.py      exit 0 clean, 1 with the offending lines printed
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCKED = ("tools/requirements-ci.txt", "tools/requirements-libraries.txt")
PINNED = "pip install --require-hashes -r " + LOCKED[0]


def release_workflows(wf: Path) -> list[Path]:
    out, todo = [], [wf / "release.yml"]
    while todo:
        f = todo.pop()
        if f in out or not f.is_file():
            continue
        out.append(f)
        todo += [wf / m for m in re.findall(r"uses:\s*\./\.github/workflows/([\w.-]+\.ya?ml)", f.read_text(encoding="utf-8"))]
    return sorted(out)


def unpinned(root: Path = ROOT) -> list[str]:
    bad = []
    for f in release_workflows(root / ".github" / "workflows"):
        for n, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
            for cmd in re.findall(r"pip3? install[^&|;\n]*", line):
                if not re.fullmatch(r"pip3? install --require-hashes -r (" + "|".join(map(re.escape, LOCKED)) + ")", cmd.strip()):
                    bad.append(f"{f.relative_to(root)}:{n}: {cmd.strip()}")
    return bad


def main() -> int:
    bad = unpinned()
    for b in bad:
        print("FAIL unpinned pip install in a release job (use `" + PINNED + "`): " + b)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
