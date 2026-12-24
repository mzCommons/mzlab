"""`table.trend@1` in the `flowtab` .wasm (mzlab-feat-wasm, feature `flow_tab`, through Node: `flow_trend`, the function the browser calls) gives the same bytes as
the native step of a `flow run` (the step has no command of its own: `mzlab-cli flow run` is its CLI route) on the same `.mzfeat` of the synthetic unit-resolution files of `tools/lr_synthetic.py`,
with a samples file that gives T0, a blank and a treated series with two times, and an annot/1 of invented levels. The trend rules are tested in `crates/mzlab-feat/tests/trend.rs`. Skipped on a
machine without cargo, wasm-bindgen, node or numpy; in CI (GITHUB_ACTIONS) a missing tool FAILS `test_the_tools_are_there_in_ci` and numpy is required, so the wasm leg never goes quiet."""
import json
import shutil
import sys
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

from cargo_util import CI, CommandError, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = ["LR_bench-noise-s1.mzML", "LR_bench-blank-s1.mzML", "LR_bench-s1.mzML"]
NODE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, name, table, samples, levels] = process.argv.slice(1);
const read = p => (p ? fs.readFileSync(p) : new Uint8Array(0));
try { process.stdout.write(w.flow_trend(params, name, fs.readFileSync(table), read(samples), read(levels))); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""
LEVELS = {"format": "annot/1", "rows": [{"id": "1", "level": "2a", "why": "invented"}]}


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/lr_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("trend")
    import lr_synthetic
    lr_synthetic.make(d, 1)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    build("-p", "mzlab-cli")
    names = [str(d / n) for n in NAMES]
    out = cli("sample", "table", *names).stdout
    doc = json.loads(out[out.index("{"):])
    # the first file is T0 (time 0), the middle one the blank the CLI found, the last one a treated series at 10 min
    doc["samples"][0].update(kind="t0", time=0.0, time_min=0.0)
    doc["samples"][2].update(series="A", time=10.0, time_min=10.0)
    (d / "samples.json").write_text(json.dumps(doc), encoding="utf-8")
    # no treated file: no condition has two points
    (d / "none.json").write_text(json.dumps({**doc, "samples": [dict(s, kind="blank", series="", time=None, time_min=None) for s in doc["samples"]]}), encoding="utf-8")
    (d / "levels.json").write_text(json.dumps(LEVELS), encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}, {"name": "levels.json", "type": "annot"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                      {"id": "tr", "step": "table.trend@1", "in": {"table": "gap.table", "samples": "file:samples.json", "levels": "file:levels.json"}}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "run"))
    return d


def wasm(work, table, samples=None, levels=None, params=None):
    args = ["node", "-e", NODE, str(work / "pkg"), json.dumps(params or {}), table.name, str(table), str(samples) if samples else "", str(levels) if levels else ""]
    return run(*args).stdout


def test_the_step_of_the_flow_and_the_wasm_write_the_same_bytes(work):
    got = wasm(work, work / "run" / "gap.mzfeat", work / "samples.json", work / "levels.json")
    assert not got.startswith("ERROR"), got
    assert (work / "run" / "tr.json").read_text(encoding="utf-8") == got
    doc = json.loads(got)
    assert doc["schema"] == "trend/1" and doc["rows"]
    assert sorted(r["rank"] for r in doc["rows"]) == list(range(1, len(doc["rows"]) + 1))
    # two points: no line fit, and every row says so
    assert all(r["few_points"] and r["fit"] is None for r in doc["rows"])
    assert doc["rows"][0]["level"] == "2a" and doc["rows"][0]["parts"]["level"] == 0.75
    assert any(c["key"] == "weights" for c in doc["choices"])
    # the output respects trend/1, the schema `mzlab-cli schema` serves
    schema = json.loads((ROOT / "docs/schemi/trend-1.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    assert json.loads(cli("schema", "trend/1").stdout) == schema
    assert not list(Draft202012Validator(schema).iter_errors(doc))


def test_given_weights_give_the_same_bytes_in_the_flow_and_the_wasm(work):
    plan = json.loads((work / "plan.json").read_text(encoding="utf-8"))
    plan["steps"][-1]["params"] = {"w_trend": 1, "w_intensity": 0, "w_level": 0}
    (work / "plan_w.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(work / "plan_w.json"), "--in", str(work), "--out", str(work / "run_w"))
    got = wasm(work, work / "run" / "gap.mzfeat", work / "samples.json", work / "levels.json", {"w_trend": 1, "w_intensity": 0, "w_level": 0})
    assert (work / "run_w" / "tr.json").read_text(encoding="utf-8") == got
    assert json.loads(got)["params"]["w_level"] == 0


def test_the_same_error_key_in_the_wasm_and_the_flow(work):
    got = wasm(work, work / "run" / "gap.mzfeat", work / "none.json")
    assert got.startswith("ERROR") and "err.trend.points" in got, got
    plan = {"format": "mzflow/2", "inputs": [{"name": "gap.mzfeat", "type": "table"}, {"name": "none.json", "type": "samples"}],
            "steps": [{"id": "tr", "step": "table.trend@1", "in": {"table": "file:gap.mzfeat", "samples": "file:none.json"}}]}
    (work / "bad_plan.json").write_text(json.dumps(plan), encoding="utf-8")
    shutil.copy(work / "none.json", work / "run" / "none.json")   # the plan reads its inputs from one folder
    with pytest.raises(CommandError) as e:
        cli("flow", "run", str(work / "bad_plan.json"), "--in", str(work / "run"), "--out", str(work / "bad_run"))
    assert "err.trend.points" in e.value.stdout + e.value.stderr, (e.value.stdout, e.value.stderr)
