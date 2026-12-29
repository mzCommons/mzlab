"""Every reason the calibration writes in its log (the list of docs/agenti/calibration.md, itself complete) has words in the Flow card."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def test_every_reason_of_the_curve_log_has_words():
    doc = (ROOT / "docs/agenti/calibration.md").read_text(encoding="utf-8")
    reasons = set(re.findall(r"`(\w+)`", re.search(r"^- Log `log\[\]`.*?`reason` \((.*?)\)", doc, re.M | re.S).group(1)))
    table = ROOT / "crates/mzlab-ops/src/run/table"
    source = "\n".join((table / f).read_text(encoding="utf-8") for f in ("curve.rs", "curve_limits.rs", "curve_checks.rs", "curve_ratio.rs", "curve_recovery.rs"))
    written = set(re.findall(r'\.note\(\s*[^;]*?"\w+",\s*"(\w+)",', source))
    assert len(written) >= 12 and written <= reasons, written - reasons
    view = (ROOT / "flow/lazy/flow-views-curve.js").read_text(encoding="utf-8")
    words = dict(re.findall(r'(\w+): "(flow\.cal\.why\.\w+)"', view))
    lang = (ROOT / "mzlab/web/lang/en/flow-cal.js").read_text(encoding="utf-8")
    assert not {r for r in reasons if f'"{words.get(r)}":' not in lang}
