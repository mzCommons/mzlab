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


def test_the_page_sends_the_run_report_the_documents_it_reads():
    """`READ_BY_REPORT` of flow-web-prov.js must match every member and format the report reads (run_report.rs, run_report_reg.rs): a document it
    does not match is not sent to the engine, so a new format read there that is missing here would drop from the report without an error."""
    page = (ROOT / "flow/lazy/flow-web-prov.js").read_text(encoding="utf-8")
    rx = re.search(r"const READ_BY_REPORT = /(.*)/;", page).group(1).replace("\\/", "/")
    test = re.compile(rx)
    rust = "".join((ROOT / "crates/mzlab-core/src/flow" / n).read_text(encoding="utf-8") for n in ("run_report.rs", "run_report_reg.rs"))
    reads = set(re.findall(r'"(?:format|schema)"\)[^\n]*?"([a-z]+/\d)"', rust)) | set(re.findall(r'get\("(roles|regulatory|suspect_files)"\)', rust))
    reads -= {"prov/1"}      # the record itself, not a document of a step
    assert {"annot/1", "report/2", "screen/1", "roles", "regulatory", "suspect_files"} <= reads, sorted(reads)
    for name in sorted(reads):
        text = f'{{"format":"{name}"}}' if "/" in name else f'{{"{name}":1}}'
        assert test.search(text), name
