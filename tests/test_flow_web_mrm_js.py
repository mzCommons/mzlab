"""features.mrm in the page (flow/lazy/flow-web-transitions.js) through Node with a mock of the page: the files open in Data go to `flow_mrm` of flowstat with the parameters of the instance merged
over the defaults, the table is kept in OPFS under the key of the job (and as the last table of the page), a second run finds it with its warnings, a file that is not open leaves the step to the
computer and an error of the engine reaches the page as its key. The .wasm half is checked by tests/test_flowstat_mrm_wasm.py. Fails in CI without node."""
import json
import os
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
pytestmark = pytest.mark.skipif(not shutil.which("node") and not os.environ.get("GITHUB_ACTIONS"), reason="node not available")
WARNING = "warn.flow.mrm.repeated"


def page(answer, warnings=(), files="a.mzML,bb.mzML"):
    p = subprocess.run(["node", str(ROOT / "tests" / "flow_web_mrm_node.js"), str(ROOT), answer, json.dumps(list(warnings)), files], capture_output=True, encoding="utf-8", cwd=ROOT)
    assert p.returncode == 0, p.stderr
    return json.loads(p.stdout)


def test_the_page_sends_the_files_to_the_engine_and_keeps_the_table():
    got = page("7,8,9")
    (asked,) = got["asked"]
    assert asked == {"params": {"snr": 5, "fill": True}, "manifest": [{"name": "a.mzML", "len": 6}, {"name": "bb.mzML", "len": 7}], "blobs": [6, 7], "budgetMb": 256}
    assert got["written"] == [{"path": "d/spec.mzfeat", "bytes": [7, 8, 9]}, {"path": "latest", "bytes": [7, 8, 9]}]
    assert got["first"] == [["started", None], ["finished", None]] and got["freed"] == 1


def test_a_second_run_reads_the_kept_table_and_says_its_warnings_again():
    got = page("7,8,9", [WARNING])
    assert len(got["asked"]) == 1 and got["calls"] == [["cached", None]]
    assert got["first"][-1] == ["finished", [WARNING]]
    assert got["note"] == got["noteAgain"] == f"[{WARNING}]"


def test_a_file_that_is_not_open_leaves_the_step_to_the_computer():
    got = page("7,8,9", files="a.mzML")
    assert got["first"] == [["block", "platform.computer"]] and not got["asked"] and not got["written"]


def test_a_vendor_file_is_read_as_its_mzml_and_the_copy_goes():
    got = page("7,8,9", files="a.mzML,*bb.mzML")
    (asked,) = got["asked"]
    assert asked["manifest"] == [{"name": "a.mzML", "len": 6}, {"name": "bb.mzML", "len": 14}] and asked["blobs"] == [6, 14]
    assert got["converted"] == ["bb.mzML"] and got["dropped"] == ["conv/bb.mzML"]
    assert got["first"] == [["started", None], ["finished", None]] and got["calls"] == [["cached", None]]


def test_a_vendor_file_that_cannot_be_written_stops_the_step_with_its_key():
    got = page("7,8,9", files="*a.mzML,!bb.mzML")
    assert got["held"] == {"key": "err.file.truncated", "params": {"file": "bb.mzML"}} and not got["asked"] and not got["written"]
    assert got["dropped"] == ["conv/a.mzML"] * 2    # both runs of the script


def test_an_error_of_the_engine_reaches_the_page_as_its_key():
    got = page("ERR" + json.dumps({"error_key": "err.flow.mrm.noTransitions", "params": {}}))
    assert got["held"] == {"key": "err.flow.mrm.noTransitions", "params": {}} and not got["written"]


def test_node_is_there_in_ci():
    assert shutil.which("node") or not os.environ.get("GITHUB_ACTIONS")
