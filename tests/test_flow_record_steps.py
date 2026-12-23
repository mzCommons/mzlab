"""The page writes a record only when it knows every step of the plan (`STEPS` of flow-web-prov.js), and without a record there is no Save result: the steps of the automatic presets
are all there. Reads sources only, so it never skips; the record itself is compared with `flow batch` in tests_e2e/e2e_flow_web_prov.py."""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def test_the_record_of_the_page_covers_every_step_of_the_presets():
    page = (ROOT / "flow/lazy/flow-web-prov.js").read_text(encoding="utf-8")
    known = set(re.findall(r'"([\w.]+)"', re.search(r"const STEPS = \[(.*?)\];", page, re.S).group(1)))
    presets = (ROOT / "crates/mzlab-core/data/flow-presets-1.json").read_text(encoding="utf-8")
    used = set(re.findall(r'"step":\s*"([\w.]+)@\d+"', presets))
    assert len(used) > 5 and not used - known, sorted(used - known)
