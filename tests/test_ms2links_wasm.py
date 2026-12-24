"""features.ms2_link@1 in the browser: `ms2_link` of the hr .wasm (through Node, as flow-web-ms2links.js does) over the .mzidx that `mzlab-cli flow run` writes gives the bytes of
the native run on the synthetic fixtures of crates/mzlab-feat/tests/data/ms2links (with and without the decisions, defaults and set windows), the same error key, and `ms2_decide`
gives the bytes of `mzlab-cli spectrum link`. Skipped without cargo, wasm-bindgen or node on a local machine; fails in CI (wasm_leg)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "crates" / "mzlab-feat" / "tests" / "data" / "ms2links"
HR = "detect,proofs,finder_edge,flow_ms2"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
DEFAULTS = {"default_half_window": 0.6, "tol_ppm": 6, "rt_window": 0.2, "weak": 0.5, "margin_s": 0}


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("hr")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", HR)))
    return d / "pkg"


def native(tmp_path, params, decisions):
    d = tmp_path / "in"
    shutil.copytree(DATA, d)
    inputs = [{"name": "dda.mzML", "type": "mzml"}, {"name": "ms2.mzML", "type": "mzml"}, {"name": "table.mzfeat", "type": "table"}]
    port = {"index": ["idx.index"], "table": "file:table.mzfeat"}
    if decisions:
        inputs.append({"name": "decisions.json", "type": "report"})
        port["decisions"] = "file:decisions.json"
    plan = {"format": "mzflow/2", "inputs": inputs, "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:dda.mzML", "file:ms2.mzML"]}},
                                                                {"id": "m", "step": "features.ms2_link@1", "in": port, "params": params}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    out = tmp_path / "out"
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(d), "--out", str(out))
    return out


def wasm(pkg, out, params, decisions):
    dec = str(DATA / "decisions.json") if decisions else "-"
    files = [f"{n}.mzML={out / ('idx-' + n + '.mzidx')}" for n in ("dda", "ms2")]
    return run("node", str(ROOT / "tests" / "ms2links_node.js"), str(pkg), json.dumps({**DEFAULTS, **params}), str(DATA / "table.mzfeat"), dec, *files).stdout


@pytest.mark.parametrize("decisions", [False, True])
@pytest.mark.parametrize("params", [{}, {"rt_window": 0.06, "tol_da": 0.1}, {"tol_ppm": 2}])
def test_wasm_and_cli_give_the_same_bytes(pkg, tmp_path, params, decisions):
    out = native(tmp_path, params, decisions)
    got = wasm(pkg, out, params, decisions)
    assert got == (out / "m.json").read_text(encoding="utf-8")
    if decisions and not params:
        assert got == (DATA / "links.json").read_text(encoding="utf-8")


def test_a_bad_decision_is_the_same_key(pkg, tmp_path):
    out = native(tmp_path, {}, False)
    bad = tmp_path / "bad.json"
    bad.write_text('{"schema":"ms2links/1","decisions":[{"op":"move","row":1,"file":"a","precursor":1}]}', encoding="utf-8")
    files = [f"{n}.mzML={out / ('idx-' + n + '.mzidx')}" for n in ("dda", "ms2")]
    p = subprocess.run(["node", str(ROOT / "tests" / "ms2links_node.js"), str(pkg), json.dumps(DEFAULTS), str(DATA / "table.mzfeat"), str(bad), *files], capture_output=True, text=True)
    assert p.returncode == 3 and "err.ms2links.decision" in p.stderr


def test_decide_is_the_text_of_spectrum_link(pkg, tmp_path):
    decision = {"op": "unlink", "row": 2, "file": "ms2.mzML", "precursor": 250.2, "ce": 20, "note": "wrong ion"}
    got = run("node", str(ROOT / "tests" / "ms2links_node.js"), str(pkg), "--decide", str(DATA / "decisions.json"), json.dumps(decision)).stdout
    target = tmp_path / "d.json"
    cli("spectrum", "link", str(DATA / "decisions.json"), "--unlink", "--row", "2", "--file", "ms2.mzML", "--precursor", "250.2", "--ce", "20", "--note", "wrong ion", "--out", str(target))
    assert got == target.read_text(encoding="utf-8")
