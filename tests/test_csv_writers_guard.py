"""Every Rust CSV/TSV writer guards its text cells against spreadsheet formulas (crates/mzlab-core/src/csv_safe.rs, issue #4920).
A source file that doubles quotes (a CSV writer) must use `csv_safe`; PENDING lists the writers not yet routed through it (empty now), EXEMPT the ones that are not spreadsheet files:
a new writer fails here, and a pending file that adopts the helper must leave the list."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PENDING = set()
# Not writers of a file: `sheet.rs` rewrites the text of a table being read, in memory, and a guard there would change the names it reads.
# `sirius_read.rs` hands the answer of the SIRIUS service to the reader of its tables, in memory too: no spreadsheet ever opens that text.
EXEMPT = {"crates/mzlab-core/src/csv_safe/sheet.rs", "crates/mzlab-cli/src/sirius_read.rs"}


def quoting_files():
    """Rust files that double quotes the CSV way: `.replace('"', "\"\"")`."""
    out = set()
    for f in (ROOT / "crates").glob("*/src/**/*.rs"):
        if not f.name.endswith("tests.rs") and ".replace('\"', \"\\\"\\\"\")" in f.read_text(encoding="utf-8"):
            out.add(f.relative_to(ROOT).as_posix())
    return out


def test_every_csv_writer_uses_the_formula_guard():
    unguarded = {f for f in quoting_files() if "csv_safe" not in (ROOT / f).read_text(encoding="utf-8")}
    assert unguarded <= PENDING | EXEMPT, sorted(unguarded - PENDING - EXEMPT)
    assert not (PENDING - unguarded) and not (EXEMPT - unguarded), f"now guarded, remove from PENDING: {sorted(PENDING - unguarded)}"
