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
    "crates/mzlab-desktop/src/assoc_mac_tests.rs": "macOS only: `cargo test` of the job build of desktop.yml",
    "crates/mzlab-desktop/src/assoc_win_tests.rs": "Windows only: `cargo test` of the job build of desktop.yml",
    "crates/mzlab-cli/src/repeat_hint_win.rs": "Windows only: a step of the job build of desktop.yml",
    "crates/mzlab-core/src/agilent/mod.rs": "nowhere: an older copy of agilent_ext, in no program (#6615); the twin of its test runs",
    "crates/mzlab-core/tests/agilent_path.rs": "job rust",
    "crates/mzlab-core/tests/agilent_datams.rs": "job rust",
}
# tests marked `#[ignore]` on purpose, with the reason: they measure or print, run by hand. An `#[ignore]` that is not here fails the job
TIMING, PRINTS, HUGE = "a measure of time or memory", "prints a table to read, no limit to pass", "writes gigabytes"
IGNORED = {
    ("crates/mzlab-chem/tests/validation.rs", "list_atoms"): PRINTS,
    ("crates/mzlab-core/examples/raw_mzml_bench/dense_test.rs", "the_8_gb_variant_is_generated_and_deleted"): HUGE,
    ("crates/mzlab-core/src/samples/csv_tests.rs", "timing_of_the_parsers"): TIMING,
    ("crates/mzlab-core/src/scantable/tests_window.rs", "note_bench"): TIMING,
    ("crates/mzlab-core/tests/load_zd_copies.rs", "bench_scanlist_and_nearest_scan"): TIMING,
    ("crates/mzlab-core/tests/xic_sweep.rs", "bench_900_centres_against_900_single_calls"): TIMING,
    ("crates/mzlab-desktop/src/feat_export_tests.rs", "export_peak"): TIMING,
    ("crates/mzlab-feat/src/aligned_ops_tests.rs", "measure"): TIMING,
    ("crates/mzlab-feat/tests/groups.rs", "groups_speed"): TIMING,
    ("crates/mzlab-feat/tests/scale.rs", "fifty_files_of_eighty_thousand_features"): TIMING,
    ("crates/mzlab-finder-lr-wasm/tests/lr_demo.rs", "report"): PRINTS,
    ("crates/mzlab-finder-lr-wasm/tests/lr_demo.rs", "table_threshold_noise"): PRINTS,
    ("crates/mzlab-finder-lr-wasm/tests/lr_groups.rs", "one_alignment_against_one_per_condition"): PRINTS,
    ("crates/mzlab-finder-lr-wasm/tests/lr_groups.rs", "scale"): TIMING,
    ("crates/mzlab-finder-lr-wasm/tests/lr_late.rs", "measure"): PRINTS,
    ("crates/mzlab-finder-lr-wasm/tests/lr_recall.rs", "bench_recall_false_positives"): PRINTS,
    ("crates/mzlab-finder-lr-wasm/tests/lr_recall.rs", "table_threshold_recall"): PRINTS,
    ("crates/mzlab-lettori-wasm/src/reading/session_tests.rs", "measure_a_chromatogram_of_a_million_points"): TIMING,
    ("crates/mzlab-lettori/tests/sqlite_columns.rs", "timing_of_a_million_row_scan"): TIMING,
}


def missing(lines: list[str], root: Path = ROOT) -> list[str]:
    """`file: test` of every test of the crates tested whole that no program ran (nor IGNORED lists)."""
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
                    if (rel, name) not in IGNORED:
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
        print("Marked `#[ignore]`: take the mark away, or list a measure in IGNORED with its reason. Otherwise turn on their feature in a command of .github/workflows/rust.yml, or name their file with `mod`.")
    return 1 if lost else 0


if __name__ == "__main__":
    sys.exit(main())
