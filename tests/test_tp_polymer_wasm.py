"""A polymer as the parent of `tp.generate` in the browser: `tp_generate` of the mzlab-feat-wasm .wasm (through Node) gives the bytes of `mzlab-cli flow run` for a parent file
`{"polymer": {...}}`, with the plan's defaults and with the parameters the Flow button writes (#9298). Skipped on a machine without cargo, wasm-bindgen or node, never in CI."""
import json
import shutil
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module
from test_tp_polymer import worked

ROOT = Path(__file__).resolve().parents[1]
RULES = ROOT / "TP_Mine" / "data" / "regole_tp_3.json"
PARENT = json.dumps({"polymer": {"name": "Polyx", "unit": "C2H3Cl", "n": "3-8", "ends": "H/OH;H/acid", "loss": "HCl"}})
BUTTON = {"polarity": 1, "max_steps": 1, "max_per_generation": 100, "generation_log": True, "formula_filter": True, "filter_steps": 1}

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("hr")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", runner=run)))
    return d / "pkg"


@pytest.mark.parametrize("params", [{}, BUTTON], ids=["defaults", "button"])
def test_the_registry_of_a_polymer_through_wasm_is_the_one_of_flow_run(pkg, tmp_path, params):
    site = run("node", str(ROOT / "tests" / "tp_generate_node.js"), str(pkg), str(RULES), PARENT, json.dumps(params)).stdout
    (tmp_path / "parent.json").write_text(PARENT + "\n", encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": "parent.json", "type": "structure"}], "steps": [{"id": "g", "step": "tp.generate@1", "in": {"parent": "file:parent.json"}, "params": params}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(tmp_path / "out"))
    native = (tmp_path / "out" / "g.json").read_text(encoding="utf-8")
    assert site == native
    reg = json.loads(site)
    assert reg["generations"]["chains"] >= 24 and any(h["label"].startswith("Polyx n=4 ") for h in reg["hypotheses"])


CHAINS_JS = """const w = require(process.argv[2] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [params, hyp, union, areas] = process.argv.slice(3);
process.stdout.write(w.flow_tp_chains(params, fs.readFileSync(hyp), fs.readFileSync(union), fs.readFileSync(areas)));"""


@pytest.fixture(scope="module")
def flow_tab(tmp_path_factory):
    d = tmp_path_factory.mktemp("tab")
    wasm = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab", runner=run)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm))
    (d / "chains.js").write_text(CHAINS_JS, encoding="utf-8")
    return d


def test_the_table_of_the_products_through_wasm_is_the_one_of_flow_run(flow_tab, tmp_path):
    out = worked(tmp_path, True, 40)
    made = json.loads(run("node", str(flow_tab / "chains.js"), str(flow_tab / "pkg"), "{}", str(out / "tpg.json"), str(out / "tpu.union.json"), str(out / "tpq.csv")).stdout)
    assert made["csv"] == (out / "tpm.csv").read_text(encoding="utf-8")
    assert made["json"] == (out / "tpm.json").read_text(encoding="utf-8")


def test_a_polymer_cell_that_cannot_be_read_is_a_keyed_error(pkg):
    import subprocess
    bad = json.dumps({"polymer": {"unit": "C2H3Cl", "n": "8-3"}})
    r = subprocess.run(["node", str(ROOT / "tests" / "tp_generate_node.js"), str(pkg), str(RULES), bad, "{}"], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 1 and '"error_key":"err.tp.polymer"' in r.stderr, r.stderr   # Node prints the thrown JSON text with its stack
