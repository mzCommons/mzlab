"""chrom.transitions@3 on a trace with a one-point spike: `flow_transitions` of the flowtab .wasm (through Node, as the page calls it) gives the bytes of `mzlab-cli flow run`,
and both list the two real peaks of the channel (2.0 and 4.0 min) that the spike at 5.0 min used to hide from the candidates. With the shape gates on, both write the same
`bad_shape`/`forced` rows and refuse a gate out of its range with the same key (`flow run` exit 1). Synthetic mzML from tools/dati_sintetici.
Skipped without cargo, wasm-bindgen, node or numpy on a local machine; in CI it fails instead."""
import json
import sys
from pathlib import Path

import pytest
from cargo_util import CI, CommandError, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

TABLE = "name;q1;q3;polarity;rt;rt_window;isomer_group\nparent;237.1;194.1;+;;;\nearly;237.1;194.1;+;2.0;;\n"
SAMPLES = {"a.mzML": 1.0, "b.mzML": 0.5}


def write_mzml(path, scale):
    """One SRM channel, 0-8 min at 0.02 min: peaks at 2.0 and 4.0 min and a one-point spike (1e5 counts) at 5.0 min."""
    np = pytest.importorskip("numpy") if not CI else __import__("numpy")
    import dati_sintetici as d
    t = np.arange(401) * 0.02
    y = 100.0 + 5.0 * np.sin(np.arange(401) * 1.7) + scale * (2e4 * np.exp(-0.5 * ((t - 2.0) / 0.06) ** 2) + 1e4 * np.exp(-0.5 * ((t - 4.0) / 0.06) ** 2))
    y[250] += 1e5
    pol = '<cvParam cvRef="MS" accession="MS:1000130" name="positive scan" value=""/>'
    srm = "SRM SIC Q1=237.1 Q3=194.1 sample=1 period=1 experiment=1 transition=0 ce=20 name=parent"
    d._write(path, [], [d._chrom(0, "TIC", t, y), d._chrom(1, srm, t, y, pol)])


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowtab")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    return d


@pytest.fixture(scope="module")
def files(tmp_path_factory):
    d = tmp_path_factory.mktemp("in")
    for name, scale in SAMPLES.items():
        write_mzml(d / name, scale)
    (d / "table.csv").write_text(TABLE, encoding="utf-8")
    return d


def wasm(pkg, files, params):
    return run("node", str(ROOT / "tests" / "flowtab_transitions_node.js"), str(pkg / "pkg"), json.dumps(params), str(files / "table.csv"), *[str(files / n) for n in SAMPLES]).stdout


def native(files, tmp_path, params):
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "mzml"} for n in SAMPLES],
            "steps": [{"id": "tr", "step": "chrom.transitions@3", "in": {"source": ["file:" + n for n in SAMPLES]}, "params": {**params, "transitions": TABLE}}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(files), "--out", str(tmp_path / "out"))
    return (tmp_path / "out" / "tr.csv").read_text(encoding="utf-8")


def test_wasm_and_cli_list_both_peaks_beside_the_spike(pkg, files, tmp_path):
    params = {"output": "candidates", "smooth": 3, "min_points": 5}
    got = wasm(pkg, files, params)
    assert got == native(files, tmp_path, params)
    rows = [line.split(",") for line in got.splitlines()[1:]]
    # the candidate column is 8th (after the seven row columns); its apex_rt follows
    apex = sorted(float(r[8]) for r in rows)
    assert len(apex) == 2 and abs(apex[0] - 2.0) < 0.05 and abs(apex[1] - 4.0) < 0.05, got


def test_shape_gates_give_the_same_forced_rows_and_the_same_refusal(pkg, files, tmp_path):
    for output in ("peaks", "table"):
        params = {"output": output, "min_half": 40, "max_fwhm": 0, "max_asym": 1.5}
        (tmp_path / output).mkdir()
        assert wasm(pkg, files, params) == native(files, tmp_path / output, params)
    head, *rows = [line.split(",") for line in wasm(pkg, files, {"output": "peaks", "min_half": 40}).splitlines()]
    assert head[-5:] == ["state", "gate_half_pts", "gate_fwhm_s", "gate_asym", "shape_check"]
    early = [dict(zip(head, r)) for r in rows if r[1] == "early"]
    assert len(early) == 2 and all(r["peak"] == "bad_shape" and r["state"] == "forced" and r["area"] for r in early), early
    assert all(r["shape_check"] == f"half_pts {r['gate_half_pts']} < 40" for r in early), early
    # off: the bytes of a plan that never wrote the gates
    assert wasm(pkg, files, {"output": "peaks", "min_half": 0}) == wasm(pkg, files, {"output": "peaks"})
    # max_asym 0.5 is neither off (0) nor a ratio (1 or more): the browser and flow run refuse it with one key
    bad = {"output": "peaks", "max_asym": 0.5}
    with pytest.raises(CommandError) as w:
        wasm(pkg, files, bad)
    assert json.loads(w.value.stderr)["error_key"] == "err.transitions.param"
    plan = {"format": "mzflow/2", "inputs": [{"name": n, "type": "mzml"} for n in SAMPLES],
            "steps": [{"id": "tr", "step": "chrom.transitions@3", "in": {"source": ["file:" + n for n in SAMPLES]}, "params": {**bad, "transitions": TABLE}}]}
    (tmp_path / "bad.json").write_text(json.dumps(plan), encoding="utf-8")
    with pytest.raises(CommandError) as c:
        cli("flow", "run", str(tmp_path / "bad.json"), "--in", str(files), "--out", str(tmp_path / "bad"), "--json")
    assert c.value.returncode == 1
    step = json.loads(c.value.stdout)["report"]["steps"][0]
    assert (step["status"], step["error"]["error_key"], step["error"]["params"]) == ("error", "err.transitions.param", {"param": "max_asym", "value": "0.5"})
