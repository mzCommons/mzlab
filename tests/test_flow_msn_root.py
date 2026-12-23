"""Flow in the browser: the root of the fragmentation graph from the parameters `formula` and `adduct` of `spectra.msn_graph`. The page sends both and the engine
makes the ion (`msngraph::with_adduct`), as the command line does; the graphs of the shared cases are compared in tests/test_msngrafo_wasm.py. Needs node."""
import json
import shutil
import subprocess
import urllib.parse
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
CASES = json.loads((ROOT / "tests/data/msn_root/cases.json").read_text(encoding="utf-8"))
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node not available")


def queries(params):
    r = subprocess.run(["node", str(ROOT / "tests/flow_msn_root_node.js"), json.dumps(params)], capture_output=True, encoding="utf-8", check=False)
    assert r.returncode == 0, r.stderr[-2000:]
    return [dict(urllib.parse.parse_qsl(q, keep_blank_values=True)) for q in json.loads(r.stdout)]


def test_the_page_sends_the_formula_as_typed_and_the_adduct_apart():
    for case, q in zip(CASES, queries([c["params"] for c in CASES]), strict=True):
        p = case["params"]
        assert q.get("formula") == p.get("formula"), case["name"]
        assert q.get("adduct") == ((p.get("adduct", "[M+H]+") or None) if "formula" in p else None), case["name"]


def test_an_adduct_the_plan_leaves_out_is_the_default_of_the_descriptor():
    steps = json.loads((ROOT / "docs/schemi/steps-cli-1.json").read_text(encoding="utf-8"))
    step = next(s for s in steps if s["id"] == "spectra.msn_graph")
    assert queries([{"formula": "C8H10N4O2"}])[0]["adduct"] == step["params"]["properties"]["adduct"]["default"]
