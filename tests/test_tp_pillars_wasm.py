"""`tp.pillars@1` in the `flowtab` .wasm (mzlab-feat-wasm, feature `flow_tab`, through Node: `flow_tp_pillars`, the function the browser calls) gives the same bytes as the
native step of a `flow run` (its CLI route) on the `.mzfeat` that `tp.link@2` writes over the synthetic identity series of `tools/feat_synthetic.py`, with the samples file of the series
and the bundled transformation table; the output respects `docs/schemi/pillars-1.json`, served by `mzlab-cli schema`. The pillars themselves are tested in
`crates/mzlab-feat/tests/pillars.rs`. Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI a missing tool FAILS `test_the_tools_are_there_in_ci` and numpy is required."""
import json
import shutil
import subprocess
import sys

import pytest
from cargo_util import CI, ROOT, build, cli, run, wasm_leg, wasm_module
from jsonschema import Draft202012Validator

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = ["SIN_blank", "SIN_dark", "SIN_t0", "SIN_t05min", "SIN_t10min", "SIN_t20min"]
PARENT = {"formula": "C22H31N3O4S", "rt": 1.0}
RULES = ROOT / "TP_Mine" / "data" / "regole_tp_3.json"
NODE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, name, tp, samples, rules] = process.argv.slice(1);
try { process.stdout.write(w.flow_tp_pillars(params, name, fs.readFileSync(tp), samples ? fs.readFileSync(samples) : new Uint8Array(0), fs.readFileSync(rules))); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""


def sample(n, i):
    kind, t = ("blank", None) if n.endswith("blank") else ("dark", None) if n.endswith("dark") else ("t0", 0) if n.endswith("t0") else ("sample", {"t05min": 5, "t10min": 10, "t20min": 20}[n.split("_")[1]])
    return {"compound": "", "concentration": None, "file": n + ".mzML", "istd": False, "note": "", "injection_order": i + 1, "replicate": 1, "series": "", "sha256": "", "time": t,
            "time_confirmed": False, "time_min": t, "kind": kind, "blank_kind": None, "concentration_unit": None, "time_unit": "min"}


def plan(params=None):
    return {"format": "mzflow/2", "inputs": [{"name": n + ".mzML", "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}, {"name": "parent.json", "type": "structure"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n + ".mzML" for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                      {"id": "gen", "step": "tp.generate@1", "in": {"parent": "file:parent.json"}},
                      {"id": "lnk", "step": "tp.link@2", "in": {"table": "gap.table", "samples": "file:samples.json", "parent": "file:parent.json", "index": ["idx.index"], "hypotheses": "gen.hypotheses"}},
                      {"id": "pil", "step": "tp.pillars@1", "in": {"tp": "lnk.tp", "samples": "file:samples.json"}, **({"params": params} if params else {})}]}


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/feat_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("pillars")
    subprocess.run([sys.executable, str(ROOT / "tools" / "feat_synthetic.py"), str(d / "ser"), "--only", "identita"], cwd=ROOT, check=True, capture_output=True)
    for n in NAMES:
        shutil.copy2(d / "ser" / "identita" / (n + ".mzML"), d / (n + ".mzML"))
    (d / "samples.json").write_text(json.dumps({"samples": [sample(n, i) for i, n in enumerate(NAMES)], "schema": "samples/1"}), encoding="utf-8")
    (d / "parent.json").write_text(json.dumps(PARENT), encoding="utf-8")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    build("-p", "mzlab-cli")
    (d / "plan.json").write_text(json.dumps(plan()), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "run"))
    return d


def wasm(work, params=None):
    tp = work / "run" / "lnk.mzfeat"
    return run("node", "-e", NODE, str(work / "pkg"), json.dumps(params or {}), tp.name, str(tp), str(work / "samples.json"), str(RULES)).stdout


def test_the_step_of_the_flow_and_the_wasm_write_the_same_bytes(work):
    got = wasm(work)
    assert not got.startswith("ERROR"), got
    assert (work / "run" / "pil.json").read_text(encoding="utf-8") == got
    doc = json.loads(got)
    assert doc["schema"] == "pillars/1" and doc["rows"], got[:400]
    # the defaults are printed, as a user or an agent must see them
    assert doc["params"]["cos_min"] == 0.5 and any(c["key"] == "cos_min" for c in doc["choices"])


def test_a_given_threshold_gives_the_same_bytes_in_the_flow_and_the_wasm(work):
    (work / "plan_cos.json").write_text(json.dumps(plan({"cos_min": 0.95, "rt_margin": 0.05})), encoding="utf-8")
    cli("flow", "run", str(work / "plan_cos.json"), "--in", str(work), "--out", str(work / "run_cos"))
    got = wasm(work, {"cos_min": 0.95, "rt_margin": 0.05})
    assert (work / "run_cos" / "pil.json").read_text(encoding="utf-8") == got
    assert json.loads(got)["params"]["cos_min"] == 0.95


def test_the_output_respects_the_schema_served_by_the_cli(work):
    s = json.loads((ROOT / "docs/schemi/pillars-1.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(s)
    assert json.loads(cli("schema", "pillars/1").stdout) == s
    Draft202012Validator(s).validate(json.loads((work / "run" / "pil.json").read_text(encoding="utf-8")))
