"""Whoever reads the area of a cell of the aligned table asks for its state too (CELL-READ-GUARD). In `Aligned` a cell that a file did not measure and a cell
without a peak look alike in `area`: an area read by its index alone became "no peak", 0 or "clean control" (#8320, #8367, #8379, #8406). The readers are
`measured`, `largest`, `point` and `look` (crates/mzlab-feat/src/aligned.rs). CHECKED counts the direct reads that were looked at one by one: they build the
table, copy it, look at the state beside it, or read a list of peaks or groups that has no cells. A new one fails here."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIRECT = re.compile(r"\.area\[")
FEAT = "crates/mzlab-feat/src/"
CHECKED = {
    # they define, build, fill or copy the cells (famalign: before the gap filling a cell without a peak is 0 and none is "not measured")
    FEAT + "famalign.rs": 1,
    FEAT + "aligned.rs": 1, FEAT + "aligned_ops.rs": 1, FEAT + "align.rs": 7, FEAT + "gapfill.rs": 1, FEAT + "mrm.rs": 3, FEAT + "mrm/step.rs": 1,
    FEAT + "tp/groups.rs": 1, FEAT + "untargeted/flow_align.rs": 1, FEAT + "view_table.rs": 1, "crates/mzlab-ops/src/run/table/rows_ions.rs": 1,
    # they look at the state of the same cell, or keep only positive areas (row_split: it shares out only the cells that `measured` lets through)
    # driftjoin: the median takes detected cells only; the merge copies cells and looks at the state and NaN beside them
    FEAT + "driftjoin.rs": 7, FEAT + "row_split.rs": 2,
    FEAT + "attrib/against.rs": 1, FEAT + "attrib/mod.rs": 2, FEAT + "attributio/from_untargeted.rs": 1, FEAT + "flow_compare.rs": 1, FEAT + "flow_stat.rs": 2, FEAT + "groups/presence.rs": 1,
    FEAT + "groups/prev.rs": 1, FEAT + "lrscreen_dedup.rs": 2, FEAT + "massacc/correct.rs": 3, FEAT + "plausible.rs": 1, FEAT + "polpair.rs": 1,
    FEAT + "tabcheck/cells.rs": 2, FEAT + "tablediff/mod.rs": 3, FEAT + "tp/tmax.rs": 1, FEAT + "untargeted/ident.rs": 2, FEAT + "value_state.rs": 1,
    "crates/mzlab-ops/src/run/table/quant.rs": 1,
    # a list of peaks, ions or groups, not the aligned table
    "crates/mzlab-cli/src/flow_compare_feats.rs": 2, "crates/mzlab-core/src/isogroup.rs": 4, FEAT + "attributio/export/schymanski.rs": 1, FEAT + "attributio/export/schymanski_rows.rs": 1,
    FEAT + "quality.rs": 1, FEAT + "resolve.rs": 1, FEAT + "rowmeta.rs": 6, FEAT + "target.rs": 1, FEAT + "untargeted/pipeline.rs": 1,
}
# the old unit-resolution engine keeps its own table; it takes no new code
LEGACY = FEAT + "legacy/"


def direct_reads(text):
    """The direct reads of an area in the source `text`, its comments left out."""
    return sum(len(DIRECT.findall(line.split("//")[0])) for line in text.splitlines())


def found():
    out = {}
    for f in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        name = f.relative_to(ROOT).as_posix()
        if f.name.endswith("tests.rs") or "/tests/" in name or name.startswith(LEGACY):
            continue
        if n := direct_reads(f.read_text(encoding="utf-8")):
            out[name] = n
    return out


def test_no_new_code_reads_an_area_without_its_state():
    now = found()
    new = {f: n for f, n in now.items() if n > CHECKED.get(f, 0)}
    assert not new, f"read the cell with Aligned::measured, largest, point or look; a read that needs the raw area goes in CHECKED with its reason: {new}"
    gone = {f: n for f, n in CHECKED.items() if now.get(f, 0) < n}
    assert not gone, f"these files read fewer areas than CHECKED says, lower it: {gone}"


def test_the_count_sees_code_and_not_comments():
    assert direct_reads("let a = t.area[t.cell(r, k)];\n// t.area[c] is the raw value\nlet b = t.point(r, k);\n") == 1
    assert direct_reads("(t.area[x], t.area[y])") == 2
