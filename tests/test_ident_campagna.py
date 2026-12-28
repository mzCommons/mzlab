"""«Libraries» tab of a campaign feature (mzlab/web/ident-campagna.js): the decision JSON it builds is the fixture the CLI test saves (`campaign decide`, golden CSV),
so the page, the site engine and the CLI write the same bytes; the feature's MS2 becomes the query; the levels the engine does not take stay with the cascade."""
import json, shutil, subprocess
from pathlib import Path
import pytest

ROOT = Path(__file__).resolve().parent.parent
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is needed")

def out():
    r = subprocess.run(["node", str(ROOT / "tests" / "ident_campagna_node.mjs")], capture_output=True, text=True, check=True)
    return json.loads(r.stdout)

def test_decision_is_the_fixture_of_the_cli_test():
    want = json.loads((ROOT / "tests/golden/attributio/banco/decisione_libreria.json").read_text())
    assert out()["decision"] == want

def test_analog_has_its_type_and_no_level():
    a = out()["analog"]
    assert a["evidence"]["type"] == "analog" and a["level"] == "" and a["evidence"]["delta_formula"] == "+CH2"

def test_a_keyed_candidate_says_what_the_match_does_not_confirm():
    assert out()["keyed"]["evidence"]["note"] == "Reference AAAAAAAAAAAAAA-BBBBBBBBBB-N. Supported resolution: connectivity; stereochemistry unconfirmed."

def test_level_outside_the_engine_list_stays_with_the_cascade():
    assert out()["badLevel"] == ""

def test_feature_spectrum():
    o = out()
    q = o["spectrum"]["_q"]
    assert q["peaks"] == [[100.05, 100], [150.2, 40]] and q["prec"] == 200.1 and q["pol"] == -1 and q["prof"]["unit"] == "ppm"
    assert o["none"] is None
