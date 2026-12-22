"""features.mrm@1: `flow_mrm` of the flowstat .wasm (through Node, as the page calls it) gives the bytes of the `.mzfeat` of `mzlab-cli flow run`, with the default and with other parameters, the same
warnings and the same error on files without a transition. Synthetic mzML from tools/dati_sintetici: a transition only one file has, one acquired twice, one whose RT a file does not reach.
Skipped without cargo, wasm-bindgen, node or numpy on a local machine; in CI it fails instead."""
import json
import sys
from pathlib import Path

import pytest
from cargo_util import CI, CommandError, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

A, B, C = (300.1, 100.1), (310.2, 120.3), (320.3, 140.5)
# file: (transition, collision energy, end of the trace in minutes, peaks as (RT, height))
FILES = {
    "a.mzML": [(A, 20, 8, [(3.0, 9e3), (3.4, 4e3)]), (B, 20, 8, [(5.0, 8e3)]), (C, 20, 8, [(6.5, 7e3)])],
    "b.mzML": [(A, 20, 8, [(3.03, 5e3)]), (A, 40, 8, [(3.03, 2e3)]), (C, 20, 5, [])],
}


def write_mzml(path, traces):
    np = pytest.importorskip("numpy") if not CI else __import__("numpy")
    import dati_sintetici as d
    chroms = []
    for k, ((q1, q3), ce, end, peaks) in enumerate(traces):
        t = np.arange(end * 100 + 1) * 0.01
        y = 20.0 + np.arange(len(t)) * 7 % 5
        for rt, h in peaks:
            y = y + h * np.exp(-0.5 * ((t - rt) / 0.05) ** 2)
        chroms.append(d._chrom(k, f"SRM SIC Q1={q1} Q3={q3} sample=1 period=1 experiment=1 transition={k} ce={ce}" if q3 else f"SIM SIC Q1={q1} sample=1", t, y))
    d._write(path, [], chroms)


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowstat")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_stat")))
    return d / "pkg"


@pytest.fixture(scope="module")
def files(tmp_path_factory):
    d = tmp_path_factory.mktemp("in")
    for name, traces in FILES.items():
        write_mzml(d / name, traces)
    write_mzml(d / "sim.mzML", [((300.1, None), 0, 8, [(3.0, 9e3)])])
    return d


def wasm(pkg, files, out, params, names):
    said = run("node", str(ROOT / "tests" / "flowstat_mrm_node.js"), str(pkg), json.dumps(params), str(out), *[str(files / n) for n in names]).stdout
    return out.read_bytes(), json.loads(said)


def native(files, d, params, names):
    d.mkdir()
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "mzml"} for n in names],
            "steps": [{"id": "m", "step": "features.mrm@1", "in": {"source": ["file:" + n for n in names]}, "params": params}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    said = cli("flow", "run", str(d / "plan.json"), "--in", str(files), "--out", str(d / "out"), "--json").stdout
    return (d / "out" / "m.mzfeat").read_bytes(), said


@pytest.mark.parametrize("params", [{}, {"snr": 4, "min_height": 30, "rt_gap": 0.02, "fill": False}])
def test_wasm_and_cli_write_the_same_table(pkg, files, tmp_path, params):
    got, warnings = wasm(pkg, files, tmp_path / "wasm.mzfeat", params, list(FILES))
    want, said = native(files, tmp_path / "cli", params, list(FILES))
    assert got == want
    assert warnings == ["warn.flow.mrm.repeated"] and warnings[0] in said


def test_wasm_and_cli_refuse_files_without_a_transition_with_one_key(pkg, files, tmp_path):
    with pytest.raises(CommandError) as w:
        wasm(pkg, files, tmp_path / "none.mzfeat", {}, ["sim.mzML"])
    assert json.loads(w.value.stderr)["error_key"] == "err.flow.mrm.noTransitions"
    with pytest.raises(CommandError) as c:
        native(files, tmp_path / "none", {}, ["sim.mzML"])
    assert json.loads(c.value.stdout)["report"]["steps"][0]["error"]["error_key"] == "err.flow.mrm.noTransitions"
