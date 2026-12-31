"""`tp.fragscan` in the browser Flow (flow/lazy/flow-web-fragscan.js): one call of the route `api/rawms2?op=parent` per file of the plan that is open in Data, the m/z of the parent ion
from the Rust of the app, no `reference` run (the route reads one run: that plan stays with the app), a file that is not open is an error to show, and the card lists the groups with the
chance level of their run. The route and the card are run in a browser by tests_e2e/. Needs node."""
import json
import shutil
import subprocess
import urllib.parse
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node not available")


def node(case):
    r = subprocess.run(["node", str(ROOT / "tests/flow_fragscan_node.js"), case], capture_output=True, encoding="utf-8", check=False)
    assert r.returncode == 0, r.stderr[-2000:]
    return json.loads(r.stdout)


def test_each_open_file_is_asked_once_with_the_parent_ion_and_the_ions():
    got = node("run")
    queries = [dict(urllib.parse.parse_qsl(u.split("?", 1)[1])) for u in got["asked"]]
    assert [q["k"] for q in queries] == ["0", "1"]
    for q in queries:
        assert q["op"] == "parent" and q["parent"] == "236.12812" and q["ions"] == "171.1,193.0,211.1" and q["limit"] == "0"
        assert q["alpha"] == "0.000001" and q["min_rel"] == "2"
    assert [c[0] for c in got["calls"]] == ["started", "progress", "progress", "finished"]


def test_the_document_has_the_members_summary_and_rows_of_every_file():
    got = node("run")
    doc = got["doc"]
    assert got["name"] == "fs.json" and doc["schema"] == "raw-ms2/1"
    assert [f["file"] for f in doc["files"]] == ["a.mzML", "b.mzML"] and all(f["control"]["max"] == 1 for f in doc["files"])
    assert [s["n_groups_found"] for s in doc["summary"]] == [1, 1]
    assert [r["file"] for r in doc["rows"]] == ["a.mzML", "b.mzML"] and doc["rows"][0]["n_kept"] == 2
    assert doc["query"]["ions"] == "171.1,193.0,211.1" and doc["query"]["parent"] == 236.12812


def test_a_plan_with_a_reference_run_stays_with_the_app():
    got = node("reference")
    assert got["asked"] == [] and got["calls"] == [["block", "platform.computer"]]


def test_a_file_that_is_not_open_is_an_error_to_show():
    got = node("closed")
    assert got["error"] == "err.flow.msn.open" and got["params"] == {"input": "z.mzML"} and got["asked"] == []


def test_the_card_gives_the_chance_level_beside_the_groups():
    got = node("card")
    assert "same search with the ions moved gives 0.5 on average and 1 at most" in got["text"]
    assert "A group is evidence" in got["text"]
    assert got["table"]["head"][:3] == ["File", "RT (min)", "Precursor m/z"]
    assert got["table"]["rows"][0][:4] == ["a.mzML", "5.1", "250.1234", "13.9953"]


def test_a_refusal_of_the_route_with_an_empty_value_says_none_not_an_empty_placeholder():
    got = node("refused")
    assert got["error"] == "err.raw.ms2.param" and got["params"] == {"name": "ions", "value": "none"}
