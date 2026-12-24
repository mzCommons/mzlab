"""Presence judged against the noise of the row window (`row-noise/1`) on the site: `flow_row_noise` of the hr .wasm over the .mzidx of the time-0 file, then `flow_compare` (and `flow_kinetic_class`) of the
`flowtab` .wasm with the text as `row_noise`, as the page does through Node, give the bytes of `mzlab-cli table compare --index` and of the native
step of `flow run` with the `index` port, on the synthetic unit-resolution files of `tools/lr_synthetic.py` (no blank). Skipped on a machine without cargo, wasm-bindgen, node or numpy; in CI a
missing tool FAILS `test_the_tools_are_there_in_ci`, so the wasm leg never goes quiet."""
import json
import sys
from pathlib import Path

import pytest
from cargo_util import CI, build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
HR = "detect,proofs,finder,finder_edge,finder_msn,flow_ms2"
NAMES = ["LR_bench-noise-s1.mzML", "LR_bench-blank-s1.mzML", "LR_bench-s1.mzML"]
REF = "LR_bench-noise*"


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    try:
        import numpy  # noqa: F401
    except ImportError:
        if CI:
            pytest.fail("numpy must be installed in CI: tools/lr_synthetic.py needs it")
        pytest.skip("numpy not available")
    d = tmp_path_factory.mktemp("rownoise")
    import lr_synthetic
    lr_synthetic.make(d, 1)
    for out, feature in (("hr", HR), ("flowtab", "flow_tab")):
        run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / out), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", feature)))
    build("-p", "mzlab-cli")
    (d / "samples.json").write_text(cli("sample", "table", *[str(d / n) for n in NAMES]).stdout, encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "raw"} for n in NAMES] + [{"name": "samples.json", "type": "samples"}],
            "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "run"))
    return d


def index_of(work):
    return work / "run" / "idx-LR_bench-noise-s1.mzidx"


def wasm(work, kind, params, samples=None):
    return run("node", str(ROOT / "tests" / "row_noise_node.js"), str(work / "hr"), str(work / "flowtab"), kind, json.dumps(params), str(work / "run" / "gap.mzfeat"),
               str(samples) if samples else "-", f"LR_bench-noise-s1.mzML={index_of(work)}").stdout


def test_the_site_the_command_and_the_step_give_the_same_bytes(work):
    got = wasm(work, "compare", {"ref": REF})
    assert not got.startswith("ERROR"), got
    assert got == cli("table", "compare", str(work / "run" / "gap.mzfeat"), "--ref", REF, "--index", str(index_of(work))).stdout.removesuffix("\n")
    doc = json.loads(got)
    assert doc["params"]["pseudocount_origin"] == "noise"
    plan = {"format": "mzflow/2", "inputs": [{"name": "gap.mzfeat", "type": "table"}, {"name": "idx-LR_bench-noise-s1.mzidx", "type": "mzidx"}],
            "steps": [{"id": "cmp", "step": "table.compare@1", "in": {"table": "file:gap.mzfeat", "index": ["file:idx-LR_bench-noise-s1.mzidx"]}, "params": {"ref": REF}}]}
    (work / "noise_plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(work / "noise_plan.json"), "--in", str(work / "run"), "--out", str(work / "noise_run"))
    assert (work / "noise_run" / "cmp.json").read_text(encoding="utf-8") == got


def test_the_median_rule_and_a_given_number_leave_the_text_of_a_call_without_indexes(work):
    for params in ({"ref": REF, "pseudocount_rule": "median"}, {"ref": REF, "pseudocount": 5000}):
        got = wasm(work, "compare", params)
        flags = ["--pseudocount", "median" if "pseudocount_rule" in params else "5000"]
        assert got == cli("table", "compare", str(work / "run" / "gap.mzfeat"), "--ref", REF, *flags).stdout.removesuffix("\n")


def test_kinetic_class_takes_the_same_noise_text(work):
    got = wasm(work, "kinetic_class", {}, work / "samples.json")
    assert not got.startswith("ERROR"), got
    plan = {"format": "mzflow/2", "inputs": [{"name": "gap.mzfeat", "type": "table"}, {"name": "samples.json", "type": "samples"}, {"name": "idx-LR_bench-noise-s1.mzidx", "type": "mzidx"}],
            "steps": [{"id": "k", "step": "table.kinetic_class@1", "in": {"table": "file:gap.mzfeat", "samples": "file:samples.json", "index": ["file:idx-LR_bench-noise-s1.mzidx"]}}]}
    (work / "kin_plan.json").write_text(json.dumps(plan), encoding="utf-8")
    stage = work / "stage"
    stage.mkdir(exist_ok=True)
    for src in (work / "run" / "gap.mzfeat", work / "samples.json", index_of(work)):
        (stage / src.name).write_bytes(src.read_bytes())
    cli("flow", "run", str(work / "kin_plan.json"), "--in", str(stage), "--out", str(work / "kin_run"))
    assert (work / "kin_run" / "k.json").read_text(encoding="utf-8") == got
