"""Every tool of the catalog of the assistant (docs/schemi/tools-1.json) has a handler on the Flow page and the page has no other; the tools that read the last run give
at most 50 rows of the engine's table, refuse a column or a port that does not exist, and say the names of the files they read (stub page, invented numbers). Fails in CI without node."""
import json
import os
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
pytestmark = pytest.mark.skipif(not shutil.which("node") and not os.environ.get("GITHUB_ACTIONS"), reason="node not available")


def names(catalog):
    return [t["name"] for t in json.loads((ROOT / "docs" / "schemi" / catalog).read_text("utf-8"))["tools"]]


@pytest.fixture(scope="module")
def page():
    p = subprocess.run(["node", str(ROOT / "tests" / "llm_tool_handlers_node.js"), str(ROOT), json.dumps(sorted(names("tools-1.json")))],
                       capture_output=True, encoding="utf-8", cwd=ROOT)
    assert p.returncode == 0, p.stderr
    return json.loads(p.stdout)


def test_the_page_answers_every_tool_of_the_catalog_and_no_other(page):
    missing = {n: e for n, e in page["errors"].items() if e in ("err.llm.tool.unknown", "err.llm.tool.unavailable")}
    assert not missing
    assert sorted(page["names"]) == sorted(names("tools-1.json"))


def test_the_rows_of_the_last_table(page):
    o = page["out"]
    assert o["all"]["instance"] == "gap", "the table of the last step that made one"
    assert [r["id"] for r in o["all"]["top"]] == [1, 3, 2], "from the largest area down"
    assert o["all"]["top"][0] == {"id": 1, "mz": 210.1235, "rt": 4.568, "charge": 1, "files_with_peak": 1, "max_area": 81230, "areas": [None, 81230]}
    assert o["all"]["files"] == [{"name": "blank run", "kind": "blank"}, {"name": "day 5", "kind": "sample"}]
    assert [r["id"] for r in o["ids"]["top"]] == [3, 1]
    assert (o["where"]["rows"], o["where"]["matching"], [r["id"] for r in o["where"]["top"]]) == (3, 2, [3])
    assert o["wrong"]["bad"]["params"]["field"] == "where.column" and "max_area" in o["wrong"]["bad"]["params"]["columns"]
    assert o["opened"] == 1, "the table is read once"


def test_the_checks_of_the_last_table(page):
    o = page["out"]
    assert [c["id"] for c in o["checks"]["checks"]] == ["blank", "size"] and [c["id"] for c in o["one"]["checks"]] == ["size"]
    assert o["source"]["resolution"] == "unit" and o["source"]["tabcheck/1"]["schema"] == "tabcheck/1"


def test_a_result_is_read_by_its_port_within_the_rows_asked(page):
    o = page["out"]
    assert (o["read"]["port"], o["read"]["rows"], len(o["read"]["top"])) == ("table", 3, 2)
    assert (o["csv"]["status"], o["csv"]["rows"], len(o["csv"]["top"])) == ("done", 80, 50)
    assert o["log"]["rows"] is None and "not a table" in o["log"]["note"]
    assert o["port"]["bad"]["params"] == {"field": "port", "ports": ["stats", "log"]}


def test_a_run_fills_the_sample_list_and_says_what_waited(page):
    o = page["out"]
    assert o["run"]["steps"] == {"vars": "skipped", "match": "done"} and o["run"]["not_run"] == {"vars": "Needs a run first"}
    assert o["filled"] == ["input1.samples from Data", "typed.samples as typed"], "a list of the user is never written over"


def test_the_library_candidates_are_read_best_first(page):
    o = page["out"]
    assert o["kept"] == ["match.json"] and (o["hits"]["rows"], o["hits"]["queries"]) == (3, 2)
    assert [(h["query"], h["name"], h["candidates"]) for h in o["hits"]["top"]] == [(2, "Mosswort lactone", 1), (1, "Quillfeather acid", 2)]
    assert o["hits"]["top"][0]["formula"] is None and o["hits"]["top"][1]["mass_error_ppm"] == 1.23
    assert o["hits_refused"]["bad"]["error_key"] == "err.llm.rows.consent" and o["screen"]["rows"] is None


def test_the_files_of_a_table_are_said_for_hide_file_names(page):
    """The machine hides the names (tests_e2e/e2e_llm_names.py); a file that is no longer open is known only from the table that was read."""
    assert page["out"]["read_names"] == ["blank run", "day 5"]


def test_the_ms2_of_a_row_needs_the_consent_and_never_names_a_file(page):
    o = page["out"]
    assert o["ms2_refused"]["bad"]["error_key"] == "err.llm.peaks.consent" and o["asked_before"] == 1, "no consent, no peaks"
    m = o["ms2"]
    assert (m["id"], m["ms2"], m["precursor_mz"], m["isolated_this_row"], m["peaks_total"]) == (1, True, 210.1235, True, 4)
    assert m["peaks"] == [{"mz": 90.3, "rel": 25}, {"mz": 120.2, "rel": 100}, {"mz": 150.55, "rel": 50}], "the three most intense, by m/z, relative to the largest"
    assert "day 5" not in json.dumps(m), "no file name"
    assert o["ms2_none"]["ms2"] is False and o["ms2_row"]["bad"]["error_key"] == "err.llm.show.row"


def test_the_rows_of_a_table_need_the_consent_of_the_free_assistant(page):
    o = page["out"]
    assert [x["bad"]["error_key"] for x in o["rows_refused"]] == ["err.llm.rows.consent"] * 5
    assert "bad" not in o["log_allowed"], "the state of an output carries no row"


def test_one_row_and_its_xic_are_read_without_file_names_or_points(page):
    o = page["out"]
    r = o["row"]
    assert (r["id"], r["mz"], r["rt"], r["ms2_purity"]) == (1, 210.1235, 4.568, 0.9)
    assert [c["area"] for c in r["cells"]] == [None, 81230] and r["cells"][1]["height"] == 9000
    assert r["product"]["kinship"] == 2 and r["product"]["change"] == "+O"
    assert "day 5" not in json.dumps(r) and o["row_missing"]["bad"]["error_key"] == "err.llm.show.row"
    x = o["xic"]["files"]
    assert x[1] == {"points": 3, "apex_rt": 4.5, "height": 100, "area": 3000}, "trapezes in counts x seconds"
    assert x[0]["apex_rt"] is None and '"rt"' not in json.dumps(o["xic"]) and "day 5" not in json.dumps(o["xic"])


def test_the_quality_of_the_series_names_the_files_and_the_plots(page):
    o = page["out"]
    whole, one, none = o["quality"]
    assert whole["instance"] == "gap" and whole["files"][0]["file"] == "day 5" and whole["control"] is None
    assert whole["show"] == {"blanks": [{"show": "show_row", "args": {"table": "gap", "row": 3}}]}
    assert one["control"] == {"id": 1, "change_limit": 0.3} and one["show"]["control"]["args"]["row"] == 1
    assert none["bad"]["error_key"] == "err.llm.show.row"
    assert o["quality_refused"]["bad"]["error_key"] == "err.llm.rows.consent", "a row of the table is asked for by its id"


def test_a_methods_text_with_a_number_the_run_does_not_have_is_not_shown(page):
    o = page["out"]
    facts, good, wrong = o["methods"]
    assert facts == {"facts": "- ppm 5"} and good == {"shown": True, "numbers": 1}
    assert wrong["bad"]["error_key"] == "err.methods.numbers" and wrong["bad"]["params"]["unknown"][0]["value"] == "7"
    assert "5 ppm" in o["methods_shown"] and "7 ppm" not in o["methods_shown"] and "Save methods text" in o["methods_shown"]
    assert o["methods_asked"][0] == ["flowtab", "flow_methods_facts", '{"schema":"run-report/2"}', 2], "the record of the run and the roles of its files"


def test_the_evidence_of_the_rows_joins_the_matches_of_the_run(page):
    """`row_evidence` and `row_shortlist` send the documents of the run to the engine by the name of their step, need the consent for the rows, and keep what was put back."""
    out = page["out"]
    assert out["evidence_refused"]["bad"]["error_key"] == "err.llm.rows.consent"
    one, missing, short, kept = out["evidence"]
    assert one["rows"][0]["show"] == {"show": "show_row", "args": {"table": "gap", "row": 1}}
    assert missing["bad"]["error_key"] == "err.llm.show.row"
    assert short["left_out"] == [{"reason": "same_ion", "count": 1, "rows": [{"id": 2, "mz": 202, "rt": 2, "kept_id": 1}]}]
    assert kept["left_out"] == [] and kept["kept_count"] == 2
    asked = out["evidence_asked"]
    assert [a["candidates"] for a in asked] == [[["match", 3]]] * 3 and [a.get("keep") for a in asked] == [None, [], [2]]
