"""The windows that the Flow page uses to compare a row with the library are the ones of the search (flow/lazy/flow-button-traces.js, crates/mzlab-lib/src/flowmatch/resolution.rs)."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_the_page_compares_with_the_windows_of_the_search():
    rust = dict(re.findall(r"pub const (\w+): f64 = ([\d.]+);", (ROOT / "crates/mzlab-lib/src/flowmatch/resolution.rs").read_text(encoding="utf-8")))
    page = (ROOT / "flow/lazy/flow-button-traces.js").read_text(encoding="utf-8")
    assert f"FRAG_DA = {{ unit: {rust['UNIT_FRAG_DA']}, hr: {rust['HR_FRAG_DA']} }}, PRECURSOR_DA = {rust['UNIT_PRECURSOR_DA']};" in page
