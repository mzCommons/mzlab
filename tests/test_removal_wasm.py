"""`table.removal@1` in the `flowtab` .wasm (`flow_removal`, what the browser calls) gives the same bytes as the native step of a `flow run` (its CLI route) on the
same `.mzfeat`: two invented reactors (copies of one synthetic unit-resolution file, told apart by trailing blanks), each with an initial, an adsorbed and a light file.
The ratios themselves are tested in `crates/mzlab-feat/tests/removal.rs`. Skipped like the other wasm legs on a machine without the tools; in CI a missing tool fails."""
import json
import sys
from pathlib import Path

import pytest
from jsonschema import Draft202012Validator

from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

NAMES = [f"run{k}.mzML" for k in range(1, 7)]
PHASES = [("initial", 0), ("adsorbed", 0), ("light", 30)]
NODE = """const w = require(process.argv[1] + '/mzlab_feat_wasm.js'), fs = require('fs');
const [dir, params, name, table, samples] = process.argv.slice(1);
const t = w.flow_removal(params, name, fs.readFileSync(table), fs.readFileSync(samples)); process.stdout.write(JSON.stringify([t, w.flow_removal_sheet(t)]));"""


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/lr_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("removal")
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
        phase, minutes = PHASES[k % 3]
        s.update(kind="sample", series="", reactor_id=f"r{k // 3 + 1}", phase=phase, phase_confirmed=True, irradiation_time=minutes, irradiation_time_unit="min")
    (d / "samples.json").write_text(json.dumps(doc), encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                      {"id": "rem", "step": "table.removal@1", "in": {"table": "gap.table", "samples": "file:samples.json"}}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "run"))
    return d


def test_the_step_of_the_flow_and_the_wasm_write_the_same_bytes(work):
    got = run("node", "-e", NODE, str(work / "pkg"), "{}", "gap.mzfeat", str(work / "run" / "gap.mzfeat"), str(work / "samples.json")).stdout
    report, sheet = json.loads(got)
    assert (work / "run" / "rem.json").read_bytes() == report.encode()
    assert (work / "run" / "rem.csv").read_bytes() == sheet.encode()
    doc = json.loads(report)
    assert doc["schema"] == "removal/1" and doc["rows"] and len(doc["rows"][0]["observations"]) == 6
    # equal files: what has a baseline and an endpoint has a removal of zero
    ratios = [o["light_removal"] for r in doc["rows"] for o in r["observations"] if o["light_removal"]]
    assert ratios and all(r["percent"] == 0 for r in ratios)
    schema = json.loads((ROOT / "docs/schemi/removal-1.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    assert json.loads(cli("schema", "removal/1").stdout) == schema
    assert not list(Draft202012Validator(schema).iter_errors(doc))
