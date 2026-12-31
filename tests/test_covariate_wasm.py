"""`table.covariate@1` in the `flowtab` .wasm (`flow_covariate`, what the browser calls) gives the same bytes as the native step of a `flow run` (its CLI route) on the
same `.mzfeat`: six invented reactors (copies of one synthetic unit-resolution file, told apart by trailing blanks) with an invented pH. The counting and statistics rules
are tested in `crates/mzlab-feat/src/covariate_tests.rs`. Skipped like the other wasm legs on a machine without the tools; in CI a missing tool fails."""
import json
import sys
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

from cargo_util import CI, CommandError, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = [f"reactor{k}.mzML" for k in range(1, 7)]
NODE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, name, table, samples] = process.argv.slice(1);
try { const t = w.flow_covariate(params, name, fs.readFileSync(table), fs.readFileSync(samples)); process.stdout.write(JSON.stringify([t, w.flow_covariate_sheet(t)])); }
catch (e) { process.stdout.write('ERROR ' + String(e)); }"""


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/lr_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("covariate")
    import lr_synthetic
    lr_synthetic.make(d, 1)
    base = (d / "LR_bench-s1.mzML").read_bytes()
    for k, name in enumerate(NAMES):
        (d / name).write_bytes(base + b"\n" * k)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    build("-p", "mzlab-cli")
    out = cli("sample", "table", *[str(d / n) for n in NAMES]).stdout
    doc = json.loads(out[out.index("{"):])
    for k, s in enumerate(doc["samples"]):
        s.update(kind="sample", series="", reactor_id=f"r{k + 1}", extra={"pH": k + 1})
    (d / "samples.json").write_text(json.dumps(doc), encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                      {"id": "cov", "step": "table.covariate@1", "in": {"table": "gap.table", "samples": "file:samples.json"}, "params": {"variable": "pH"}}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "run"))
    return d


def wasm(work, params):
    return run("node", "-e", NODE, str(work / "pkg"), json.dumps(params), "gap.mzfeat", str(work / "run" / "gap.mzfeat"), str(work / "samples.json")).stdout


def test_the_step_of_the_flow_and_the_wasm_write_the_same_bytes(work):
    got = wasm(work, {"variable": "pH"})
    assert not got.startswith("ERROR"), got
    report, sheet = json.loads(got)
    assert (work / "run" / "cov.json").read_bytes() == report.encode()
    assert (work / "run" / "cov.csv").read_bytes() == sheet.encode()
    doc = json.loads(report)
    assert doc["schema"] == "covariate/1" and doc["samples"] == 6 and doc["rows"]
    first = doc["rows"][0]["strata"][0]
    # equal files: every response is constant over the reactors, so the row is descriptive and claims nothing
    assert first["n_units"] == 6 and first["descriptive"] in ("constant_response", None)
    schema = json.loads((ROOT / "docs/schemi/covariate-1.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    assert json.loads(cli("schema", "covariate/1").stdout) == schema
    assert not list(Draft202012Validator(schema).iter_errors(doc))


def test_a_variable_nobody_has_is_the_same_error_in_the_wasm_and_the_flow(work):
    got = wasm(work, {"variable": "catalyst"})
    assert got.startswith("ERROR") and "err.compare.input" in got, got
    plan = json.loads((work / "plan.json").read_text(encoding="utf-8"))
    plan["steps"][-1]["params"] = {"variable": "catalyst"}
    (work / "bad.json").write_text(json.dumps(plan), encoding="utf-8")
    with pytest.raises(CommandError) as e:
        cli("flow", "run", str(work / "bad.json"), "--in", str(work), "--out", str(work / "bad_run"))
    assert "err.compare.input" in e.value.stdout + e.value.stderr, (e.value.stdout, e.value.stderr)
