"""quant.curve@1: the flowcal .wasm (`flow_curve`, through Node) gives the bytes of `mzlab-cli flow run` on the synthetic series of
tools/synthetic_data_calibration.py, which are the golden files of crates/mzlab-cli/tests/data/calibration; the generator writes the committed inputs.
Skipped without cargo, wasm-bindgen or node."""
import json
import shutil
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "calibration"
PARAMS = {"istd": "IS", "exclude": "B|std8|saturated detector"}   # PARAMS of flow_curve_tests.rs
sys.path.insert(0, str(ROOT / "tools"))
from synthetic_data_calibration import calibration_series  # noqa: E402

needs, test_the_tools_are_there_in_ci = wasm_leg()


def test_the_generator_writes_the_committed_inputs(tmp_path):
    for p in calibration_series(tmp_path):
        assert p.read_bytes() == (DATA / p.name).read_bytes(), p.name


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowcal")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-flowcal-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), "target/wasm32-unknown-unknown/release/mzlab_flowcal_wasm.wasm")
    return d


def wasm(pkg, params, resp=DATA / "responses.csv", stds=DATA / "standards.csv"):
    return json.loads(run("node", str(ROOT / "tests" / "flowcal_wasm_node.js"), str(pkg / "pkg"), json.dumps(params), str(resp), str(stds)).stdout)


def native(tmp_path, params, data=DATA):
    for f in ("responses.csv", "standards.csv"):
        if data != tmp_path:
            shutil.copy2(data / f, tmp_path / f)
    plan = {"format": "mzflow/2", "inputs": [{"name": "responses.csv", "type": "report"}, {"name": "standards.csv", "type": "report"}],
            "steps": [{"id": "c", "step": "quant.curve@1", "in": {"responses": "file:responses.csv", "standards": "file:standards.csv"}, "params": params}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    out = tmp_path / "out"
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(out))
    return (out / "c.json").read_text(encoding="utf-8"), (out / "c.csv").read_text(encoding="utf-8")


@needs
@pytest.mark.parametrize("params", [PARAMS, {}, {"model": "quadratic", "weight": "1/x2", "istd": "IS"}, {"zero": True, "weight": "1", "signal": "height"}])
def test_wasm_and_cli_give_the_same_bytes(pkg, tmp_path, params):
    got = wasm(pkg, params)
    j, c = native(tmp_path, params)
    assert got["calibration"] == j and got["concentrations"] == c
    assert j.startswith('{"format":"calibration/1"')
    if params == PARAMS:
        assert j == (DATA / "golden.json").read_text(encoding="utf-8") and c == (DATA / "golden.csv").read_text(encoding="utf-8")
        assert "warn.flow.curve.excluded" in got["warnings"]


@needs
def test_a_line_for_each_batch_is_the_same(pkg, tmp_path):
    """Two invented batches, the second with twice the response: the same bytes, and each unknown comes back at its own amount."""
    resp, stds = "sample,name,area\n", "sample,concentration,unit,role,batch\n"
    for b, k in (("one", 100), ("two", 200)):
        for name, x, role in (("s1", 1, "standard"), ("s2", 2, "standard"), ("s3", 8, "standard"), ("q1", 4, "qc"), ("q2", 4.4, "qc"), ("u", 6, "sample")):
            resp += f"{b}-{name},A,{k * x}\n"
            stds += f"{b}-{name},{'' if role == 'sample' else 4 if role == 'qc' else x},ng/mL,{role},{b}\n"
    (tmp_path / "responses.csv").write_text(resp, encoding="utf-8")
    (tmp_path / "standards.csv").write_text(stds, encoding="utf-8")
    params = {"batches": "separate"}
    got = wasm(pkg, params, tmp_path / "responses.csv", tmp_path / "standards.csv")
    assert (got["calibration"], got["concentrations"]) == native(tmp_path, params, tmp_path)
    rows = [r.split(",") for r in got["concentrations"].splitlines()]
    amount = {r[1]: float(r[7]) for r in rows[1:]}
    assert abs(amount["one-u"] - 6) < 1e-9 and abs(amount["two-u"] - 6) < 1e-9
    doc = json.loads(got["calibration"])
    assert [c["batch"] for c in doc["curves"]] == ["one", "two"] and doc["qc_batches"][0]["n"] == 4


@needs
def test_the_matrix_effect_is_the_same(pkg, tmp_path):
    """An invented solvent series and a matrix series with a slope 20 % lower: the same bytes, the effect and its uncertainty."""
    resp, stds = "sample,name,area\n", "sample,concentration,unit,role,matrix\n"
    for name, k, matrix in (("s", (101, 97, 104, 99, 100.5, 98.5), ""), ("p", (81, 79, 80.5, 79.5, 80.2, 79.8), "plasma")):
        for i, slope in enumerate(k):
            x = 2 ** i
            resp += f"{name}{x},A,{slope * x}\n"
            stds += f"{name}{x},{x},ng/mL,standard,{matrix}\n"
    (tmp_path / "responses.csv").write_text(resp, encoding="utf-8")
    (tmp_path / "standards.csv").write_text(stds, encoding="utf-8")
    got = wasm(pkg, {}, tmp_path / "responses.csv", tmp_path / "standards.csv")
    assert (got["calibration"], got["concentrations"]) == native(tmp_path, {}, tmp_path)
    effect = json.loads(got["calibration"])["curves"][0]["matrix_effect"][0]
    assert effect["matrix"] == "plasma" and -22 < effect["pct"] < -18 and 0 < effect["u_pct"] < 3
    assert "matrix_standard" in got["concentrations"]


@needs
def test_an_error_is_the_same_key(pkg):
    with pytest.raises(Exception) as e:
        wasm(pkg, {"weight": "1/x3"})
    assert "err.flow.curve.param" in str(e.value)


QUAN = ROOT / "tests" / "data" / "quan_curve"


@needs
def test_the_calibration_view_route_is_the_golden_answer(pkg, tmp_path):
    """quan_curve (the site's api/curve) on the sample table of tests/data/quan_curve: the bytes of curve_route_tests.rs, which the app's lr_curve and
    `flow run` give too (parity_curve.rs, flow_curve_tests.rs)."""
    params = {"istd": "IS", "weight": "1/x", "exclude": "A|std5|tip clogged"}
    body = {"params": params, "responses": (QUAN / "peaks.csv").read_text(encoding="utf-8").replace("\r\n", "\n"),
            "standards": (QUAN / "samples.json").read_text(encoding="utf-8").replace("\r\n", "\n")}
    (tmp_path / "body.json").write_text(json.dumps(body), encoding="utf-8")
    got = run("node", str(ROOT / "tests" / "flowcal_wasm_node.js"), str(pkg / "pkg"), "--route", str(tmp_path / "body.json")).stdout
    assert got == (QUAN / "answer.json").read_text(encoding="utf-8").replace("\r\n", "\n")
