"""quant.competition@1: the flowcal .wasm (`flow_competition`, through Node) gives the bytes of `mzlab-cli flow run` on synthetic runs (every number
invented), with the runs table alone and with the areas of another table. Skipped without cargo, wasm-bindgen or node."""
import json
import math

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

RUNS = [(m, c, t, 1000 * math.exp(-3 / (c + k) * t)) for m, k in (("blank", 8), ("sample", 20)) for c in (2, 5, 10, 20, 50) for t in (0, 1, 2, 4, 6, 8)]
OWN = "run,matrix,concentration,time,area\n" + "".join(f"{m}-{c},{m},{c},{t},{a}\n" for m, c, t, a in RUNS)
JOINED = "run,matrix,concentration,time,file\n" + "".join(f"{m}-{c},{m},{c},{t},f{i}.mzML\n" for i, (m, c, t, a) in enumerate(RUNS))
AREAS = "file,id,area\n" + "".join(f"f{i},probe,{a}\n" for i, (*_, a) in enumerate(RUNS))
CALL = "const m=require(process.argv[1]+'/mzlab_flowcal_wasm.js'),fs=require('fs');const [p,r,a]=process.argv.slice(2);try{process.stdout.write(m.flow_competition(p,fs.readFileSync(r),a?fs.readFileSync(a):new Uint8Array()))}catch(e){console.log(String(e));process.exit(1)}"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowcal")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-flowcal-wasm")))
    return d


@pytest.mark.parametrize("params,joined", [({}, False), ({"probe_k": 2e9, "probe_source": "invented"}, False), ({"probe_k": 2e9, "probe_source": "invented", "maximum": "shared", "time_unit": "s", "seed": 7}, True)])
def test_wasm_and_cli_give_the_same_bytes(pkg, tmp_path, params, joined):
    (tmp_path / "runs.csv").write_text(JOINED if joined else OWN, encoding="utf-8")
    inputs, wires = [{"name": "runs.csv", "type": "report"}], {"runs": "file:runs.csv"}
    if joined:
        (tmp_path / "areas.csv").write_text(AREAS, encoding="utf-8")
        inputs.append({"name": "areas.csv", "type": "report"})
        wires["areas"] = "file:areas.csv"
    plan = {"format": "mzflow/2", "inputs": inputs, "steps": [{"id": "c", "step": "quant.competition@1", "in": wires, "params": params}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(tmp_path), "--out", str(tmp_path / "out"))
    native = (tmp_path / "out" / "c.json").read_text(encoding="utf-8")
    got = json.loads(run("node", "-e", CALL, str(pkg / "pkg"), json.dumps(params), str(tmp_path / "runs.csv"), str(tmp_path / "areas.csv") if joined else "").stdout)
    assert got["competition"] == native
    assert native.startswith('{"format":"competition/1"') and '"difference":{' in native
