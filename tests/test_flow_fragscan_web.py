"""`tp.fragscan` in the browser Flow (flow/lazy/flow-web-fragscan.js): one call of the route `api/rawms2?op=parent` per file of the plan that is open in Data, the m/z of the parent ion
from the Rust of the app, the scans of the `reference` run given to every question (`op=seen`), a reference that another step makes stays with the app, a file that is not open is an error to show, and the card lists the groups with the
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
    # one question per file, then the groups of the two files put together
    assert [q["op"] for q in queries] == ["parent", "parent", "union"] and [q["k"] for q in queries] == ["0", "1", "0"]
    for q in queries[:2]:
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


def test_the_groups_of_the_files_are_put_together_by_the_route_from_the_keys_the_answers_hold():
    got = node("run")
    q = dict(urllib.parse.parse_qsl(got["asked"][2].split("?", 1)[1]))
    assert q["parent"] == "236.12812" and q["files"] == "2"
    # the rows of each file (precursor, time, chance), then the groups its moved sets found
    assert q["real"] == "0:250.1234:5.1:-9.3,1:250.1234:5.1:-9.3"
    assert q["ctl"] == "1:0:250.1:5,1:1:250.1:5"
    u = got["doc"]["union"]
    assert u["n_files"] == 2 and u["summary"]["n_in_files"] == 1 and u["rows"][0]["files"] == [0, 1]


def test_the_run_before_the_treatment_gives_its_scans_to_every_question():
    got = node("reference")
    first, second = (dict(urllib.parse.parse_qsl(u.split("?", 1)[1])) for u in got["asked"])
    assert first == {"k": "1", "op": "seen"}
    assert second["k"] == "0" and second["op"] == "parent"
    # the numbers are the route's, not rounded
    assert second["seen"] == "200.1234:5.1,300.5:7.25"
    assert [c[0] for c in got["calls"]] == ["started", "progress", "finished"]


def test_with_no_ions_written_the_ions_come_from_the_infusion_of_the_table():
    got = node("table")
    q = dict(urllib.parse.parse_qsl(got["asked"][0].split("?", 1)[1]))
    assert q["op"] == "parent" and q["ions"] == "100.5,120.25,130.75"
    # the ions a plan writes are the user's: the table is not read
    q = dict(urllib.parse.parse_qsl(node("tablewritten")["asked"][0].split("?", 1)[1]))
    assert q["ions"] == "171.1,193.0,211.1"


def test_a_table_that_is_not_held_here_stays_with_the_app():
    got = node("notable")
    assert got["asked"] == [] and got["calls"] == [["block", "platform.computer"]]


def test_a_reference_that_another_step_makes_stays_with_the_app():
    got = node("otherstep")
    assert got["asked"] == [] and got["calls"] == [["block", "platform.computer"]]


def test_a_file_that_is_not_open_is_an_error_to_show():
    got = node("closed")
    assert got["error"] == "err.flow.msn.open" and got["params"] == {"input": "z.mzML"} and got["asked"] == []


def test_the_card_gives_the_chance_level_beside_the_groups():
    got = node("card")
    assert "With the ions moved, chance gives 0.5 on average and 1 at most" in got["text"]
    assert "Evidence only: read it against the chance level" in got["text"]
    assert got["table"]["head"][:4] == ["File", "RT", "m/z", "Δm/z"]
    assert got["table"]["rows"][0][:4] == ["a.mzML", "5.1", "250.1234", "13.9953"]
    # the groups the two files share, with the chance level of that count beside them
    assert "1 of 1 groups are in 2 files or more. With the ions moved, chance gives 0.5 on average and 1 at most" in got["text"]
    assert got["tables"][1]["rows"][0] == ["5.1", "250.1234", "13.9953", "2 of 2", "-9.3"]


def test_a_refusal_of_the_route_with_an_empty_value_says_none_not_an_empty_placeholder():
    got = node("refused")
    assert got["error"] == "err.raw.ms2.param" and got["params"] == {"name": "ions", "value": "none"}
