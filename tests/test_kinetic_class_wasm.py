"""`table.kinetic_class@1` in the `flowtab` .wasm (mzlab-feat-wasm, feature `flow_tab`, through Node: `flow_kinetic_class`, the function the browser calls) gives the same bytes as
the native step of a `flow run` (the step has no command of its own: `mzlab-cli flow run` is its CLI route) on the same `.mzfeat` of the synthetic unit-resolution files of `tools/lr_synthetic.py`,
with a samples file that gives T0, blank and one treated series. The classes themselves are tested in `crates/mzlab-feat/tests/kinetic_class.rs`. Skipped on a machine without cargo, wasm-bindgen, node
or numpy; in CI (GITHUB_ACTIONS) a missing tool FAILS `test_the_tools_are_there_in_ci` and numpy is required, so the wasm leg never goes quiet."""
import json
import shutil
import sys
from pathlib import Path

import pytest
from cargo_util import CI, CommandError, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = ["LR_bench-noise-s1.mzML", "LR_bench-blank-s1.mzML", "LR_bench-s1.mzML"]
NODE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, name, table, samples] = process.argv.slice(1);
try { process.stdout.write(w.flow_kinetic_class(params, name, fs.readFileSync(table), samples ? fs.readFileSync(samples) : new Uint8Array(0))); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/lr_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("kinclass")
    import lr_synthetic
    lr_synthetic.make(d, 1)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    build("-p", "mzlab-cli")
    names = [str(d / n) for n in NAMES]
    out = cli("sample", "table", *names).stdout
    doc = json.loads(out[out.index("{"):])
    # the first file is T0, the last one a treated series with a time, the middle one is the blank the CLI found
    doc["samples"][0].update(kind="t0", time=0.0, time_min=0.0)
    doc["samples"][2].update(series="A", time=10.0, time_min=10.0)
    (d / "samples.json").write_text(json.dumps(doc), encoding="utf-8")
    # a samples file that lists no sample: nothing is treated (the file names alone carry a time here, so no samples file at all would not refuse)
    (d / "none.json").write_text(json.dumps({**doc, "samples": []}), encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                      {"id": "kc", "step": "table.kinetic_class@1", "in": {"table": "gap.table", "samples": "file:samples.json"}}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "run"))
    return d


def wasm(work, table, samples=None, params=None):
    args = ["node", "-e", NODE, str(work / "pkg"), json.dumps(params or {}), table.name, str(table), str(samples) if samples else ""]
    return run(*args).stdout


def test_the_step_of_the_flow_and_the_wasm_write_the_same_bytes(work):
    got = wasm(work, work / "run" / "gap.mzfeat", work / "samples.json")
    assert not got.startswith("ERROR"), got
    assert (work / "run" / "kc.json").read_text(encoding="utf-8") == got
    doc = json.loads(got)
    assert doc["schema"] == "kinetic-class/1" and doc["rows"] and {r["class"] for r in doc["rows"]} <= {"bell", "rising", "decreasing", "background"}
    # the treated file has a time (10 min): it is treated, not left out, and the series has a point
    cond = doc["conditions"][0]
    assert cond["treated"] and not cond["ignored_no_time"] and 10.0 in cond["times"], cond
    # the defaults are printed, as a user or an agent must see them
    assert doc["params"]["factor"] == 3.0 and any(c["key"] == "factor" for c in doc["choices"])


def test_a_given_threshold_gives_the_same_bytes_in_the_flow_and_the_wasm(work):
    plan = json.loads((work / "plan.json").read_text(encoding="utf-8"))
    plan["steps"][-1]["params"] = {"factor": 1.5}
    (work / "plan_factor.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(work / "plan_factor.json"), "--in", str(work), "--out", str(work / "run_factor"))
    got = wasm(work, work / "run" / "gap.mzfeat", work / "samples.json", {"factor": 1.5})
    assert (work / "run_factor" / "kc.json").read_text(encoding="utf-8") == got
    assert json.loads(got)["params"]["factor"] == 1.5


def test_the_same_error_key_in_the_wasm_and_the_flow(work):
    # a samples file that lists no sample: no treated column, the same key on both sides
    got = wasm(work, work / "run" / "gap.mzfeat", work / "none.json")
    assert got.startswith("ERROR") and "err.kinclass.noTreated" in got, got
    plan = {"format": "mzflow/2", "inputs": [{"name": "gap.mzfeat", "type": "table"}, {"name": "none.json", "type": "samples"}],
            "steps": [{"id": "kc", "step": "table.kinetic_class@1", "in": {"table": "file:gap.mzfeat", "samples": "file:none.json"}}]}
    (work / "bad_plan.json").write_text(json.dumps(plan), encoding="utf-8")
    shutil.copy(work / "none.json", work / "run" / "none.json")   # the plan reads its inputs from one folder
    with pytest.raises(CommandError) as e:
        cli("flow", "run", str(work / "bad_plan.json"), "--in", str(work / "run"), "--out", str(work / "bad_run"))
    assert "err.kinclass.noTreated" in e.value.stdout + e.value.stderr, (e.value.stdout, e.value.stderr)


# as the page fits them (F.webQuant.shares): the falls of each share, the last share first, joined in order
NODE_SHARES = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, quant, params, name, table, samples] = process.argv.slice(1);
globalThis.FLOW = {}; require(quant);
const tab = fs.readFileSync(table), smp = fs.readFileSync(samples), cut = FLOW.webQuant.shares(w.flow_kinetic_needed(params, name, tab, smp), 3);
if (!cut.length) throw new Error("no fall to fit");
const falls = Float64Array.from(cut.slice().reverse().map(s => [...w.flow_kinetic_falls(s)]).reverse().flat());
process.stdout.write(w.flow_kinetic_class(params, name, tab, smp, falls));"""


def test_the_falls_fitted_in_shares_give_the_same_bytes(work):
    quant = ROOT / "flow" / "lazy" / "flow-web-quant.js"
    # the file with the compounds first, then two without: the rows fall, over the three times a fall needs (no T0: a row at 0 in every treated file is background)
    doc = json.loads((work / "samples.json").read_text(encoding="utf-8"))
    for k, time in enumerate([20.0, 10.0, 5.0]):
        doc["samples"][k].update(kind="sample", series="A", time=time, time_min=time)
    (work / "falling.json").write_text(json.dumps(doc), encoding="utf-8")
    args = ["{}", "gap.mzfeat", str(work / "run" / "gap.mzfeat"), str(work / "falling.json")]
    whole = run("node", "-e", NODE, str(work / "pkg"), *args).stdout
    assert run("node", "-e", NODE_SHARES, str(work / "pkg"), str(quant), *args).stdout == whole


# as the browser does it: one call makes the block, another writes the table from it
NODE_TABLE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, name, table, samples, out] = process.argv.slice(1);
try { const tab = fs.readFileSync(table); const kin = w.flow_kinetic_block(params, name, tab, samples ? fs.readFileSync(samples) : new Uint8Array(0));
  fs.writeFileSync(out, w.flow_table_with_kin(tab, kin)); process.stdout.write('OK'); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""


def test_the_table_with_the_class_columns_is_the_same_bytes_in_the_flow_and_the_wasm(work):
    plan = json.loads((work / "plan.json").read_text(encoding="utf-8"))
    plan["steps"][-1]["params"] = {"columns": "on"}
    (work / "plan_cols.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(work / "plan_cols.json"), "--in", str(work), "--out", str(work / "run_cols"))
    out = work / "wasm_cols.mzfeat"
    got = run("node", "-e", NODE_TABLE, str(work / "pkg"), json.dumps({"columns": "on"}), "gap.mzfeat", str(work / "run" / "gap.mzfeat"), str(work / "samples.json"), str(out)).stdout
    assert got == "OK", got
    native = (work / "run_cols" / "kc.features.mzfeat").read_bytes()
    assert native == out.read_bytes()
    # the report does not change when the table is asked for, and the default run (columns off) writes no table
    assert (work / "run_cols" / "kc.json").read_text(encoding="utf-8") == (work / "run" / "kc.json").read_text(encoding="utf-8")
    assert not (work / "run" / "kc.features.mzfeat").exists()
    # the class columns are in the file, beside the rows of the source table
    assert b'"kinetic-cols/1"' in native and b"kin_class" in native
