#!/usr/bin/env python3
"""Fails when a `#[test]` of a crate is in no test program of this CI job: a feature no command turns on, or a file no `mod` names.

Usage: tools/ci_tests_ran.py FILE      (FILE: what tools/ci_binari_test.py wrote with MZLAB_TESTS_RAN; last step of the Rust test jobs of rust.yml)
A test is found by its function name inside its crate; as many programs or modules must have run a name as the sources define it.
"""
from __future__ import annotations

import collections
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TEST = re.compile(r"^[ \t]*#\[test\]\s*(?:#\[[^\n]*\]\s*|//[^\n]*\n\s*)*(?:pub )?fn (\w+)", re.M)
# files whose tests this job does not run, with the reason
ELSEWHERE = {
    "crates/mzlab-cli/src/repeat_hint_win.rs": "Windows only, in no CI job yet: a step of desktop.yml follows (#6673)",
    "crates/mzlab-core/src/agilent/mod.rs": "nowhere: an older copy of agilent_ext, in no program (#6615); the twin of its test runs",
    "crates/mzlab-core/tests/agilent_path.rs": "job rust",
    "crates/mzlab-core/tests/agilent_datams.rs": "job rust",
}


def missing(lines: list[str], root: Path = ROOT) -> list[str]:
    """`file: test` of every test of the crates tested whole that no program ran."""
    ran: dict[tuple[str, str], set] = collections.defaultdict(set)
    crates = set()
    for line in lines:
        kind, crate, *rest = line.split()
        if kind == "crate":
            crates.add(crate)
        else:
            target, name = rest
            ran[crate, name.rsplit("::", 1)[-1]].add((target, name))
    out = []
    for crate in sorted(crates):
        where = collections.defaultdict(list)
        for f in sorted((root / "crates" / crate).rglob("*.rs")):
            rel = f.relative_to(root).as_posix()
            if rel not in ELSEWHERE:
                for name in TEST.findall(f.read_text(encoding="utf-8")):
                    where[name].append(rel)
        out += [f"{' or '.join(files)}: {name}" for name, files in where.items() if len(ran[crate, name]) < len(files)]
    return out


def main() -> int:
    lines = Path(sys.argv[1]).read_text(encoding="utf-8").splitlines()
    lost = missing(lines)
    for t in lost:
        print(f"::error::never run by this job: {t}")
    print(f"{sum(x.startswith('test ') for x in lines)} tests ran, {len(lost)} in the sources of the crates never run")
    if lost:
        print("Turn on their feature in a command of .github/workflows/rust.yml, or name their file with `mod`.")
    return 1 if lost else 0


if __name__ == "__main__":
    sys.exit(main())
