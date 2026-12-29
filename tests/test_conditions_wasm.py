"""`table.conditions@1` in the `flowtab` .wasm (mzlab-feat-wasm, feature `flow_tab`, through Node: `flow_conditions` and `flow_conditions_csv`, the functions the browser calls) gives the same bytes as
the native step of a `flow run` on the same `.mzfeat` of the synthetic unit-resolution files of `tools/lr_synthetic.py`, with a samples file that gives a control, a blank and a treated condition without
times. The rules are tested in `crates/mzlab-feat/tests/conditions.rs`. Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI a missing tool FAILS."""
import json
import sys
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = ["LR_bench-noise-s1.mzML", "LR_bench-blank-s1.mzML", "LR_bench-s1.mzML"]
NODE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, name, table, samples] = process.argv.slice(1);
try { const report = w.flow_conditions(params, name, fs.readFileSync(table), samples ? fs.readFileSync(samples) : new Uint8Array(0));
  process.stdout.write(JSON.stringify([report, w.flow_conditions_csv(report)])); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/lr_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("conditions")
    import lr_synthetic
    lr_synthetic.make(d, 1)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    build("-p", "mzlab-cli")
    out = cli("sample", "table", *[str(d / n) for n in NAMES]).stdout
    doc = json.loads(out[out.index("{"):])
    doc["samples"][0].update(kind="dark", series="", time=None, time_min=None)
    doc["samples"][2].update(kind="sample", series="A", time=None, time_min=None)
    (d / "samples.json").write_text(json.dumps(doc), encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                      {"id": "cnd", "step": "table.conditions@1", "in": {"table": "gap.table", "samples": "file:samples.json"}}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    return d


@pytest.mark.parametrize("params", [{}, {"conditions": "mix=lr_bench-s1,*noise*", "factor": 10, "proposed": True}])
def test_the_flow_and_the_wasm_write_the_same_bytes(work, params):
    plan = json.loads((work / "plan.json").read_text(encoding="utf-8"))
    plan["steps"][-1]["params"] = params
    (work / "one.json").write_text(json.dumps(plan), encoding="utf-8")
    out = work / ("run%d" % len(params))
    cli("flow", "run", str(work / "one.json"), "--in", str(work), "--out", str(out))
    table = out / "gap.mzfeat"
    got = run("node", "-e", NODE, str(work / "pkg"), json.dumps(params), table.name, str(table), str(work / "samples.json")).stdout
    assert not got.startswith("ERROR"), got
    report, sheet = json.loads(got)
    assert (out / "cnd.json").read_text(encoding="utf-8") == report
    assert (out / "cnd.csv").read_text(encoding="utf-8") == sheet
    doc = json.loads(report)
    assert doc["treated_only"] > 0 and doc["params"]["proposed"] is params.get("proposed", False)
    assert [c["name"] for c in doc["conditions"]] == (["mix"] if params else ["A"])
    schema = json.loads((ROOT / "docs/schemi/conditions-1.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    assert json.loads(cli("schema", "conditions/1").stdout) == schema
    assert not list(Draft202012Validator(schema).iter_errors(doc))
