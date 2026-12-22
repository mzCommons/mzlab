"""The background correction of a chromatogram trace in the browser (`trace_fondo` of the engine .wasm, through Node, as QUALITA.fondo calls it) gives the same values as
`mzlab-cli trace chrom --background SPEC` (the same `mzlab_core::trace_fondo`) on a synthetic full-scan file: every background, exact equality of every corrected intensity.
Skipped without cargo, wasm-bindgen or node on a machine; in CI it fails."""
import json
import sys
from pathlib import Path

import numpy as np
import pytest
from cargo_util import build, cli, run, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
NAN = None   # NaN travels as null through the JSON of the Node helper
# (CLI SPEC, wasm params [mode, w, zd, a0, a1, b0, b1])
CASES = [("auto", [1, 1, NAN, 0, 0, 0, 0]), ("auto:w=0.5,zd=0.2", [1, 0.5, 0.2, 0, 0, 0, 0]), ("mean:1-3", [2, 0, NAN, 1, 3, 0, 0]),
         ("median:1-3", [3, 0, NAN, 1, 3, 0, 0]), ("line:1-3,5-8", [4, 0, NAN, 1, 3, 5, 8]),
         ("poly", [5, 3, 10, 0.001, 0, 0, 0]), ("poly:order=2,below=25,tol=0.01", [5, 2, 25, 0.01, 0, 0, 0]),
         ("arpls", [6, 1e5, 1e-6, 0, 0, 0, 0]), ("arpls:lam=2e4,ratio=0.001", [6, 2e4, 0.001, 0, 0, 0, 0])]


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    d = tmp_path_factory.mktemp("fondo")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm")
    build("-p", "mzlab-cli")
    ds.full_scan(d / "a.mzML", 0, np.random.default_rng(5))
    return d


def points(work, *flags):
    doc = json.loads(cli("trace", "chrom", str(work / "a.mzML"), "--id", "tic", "--n", "100000", *flags).stdout)
    return doc, [p[0] for p in doc["points"]], [p[1] for p in doc["points"]]


@pytest.mark.parametrize("spec,params", CASES)
def test_wasm_and_cli_give_the_same_corrected_trace(work, spec, params):
    _, x, y = points(work)
    assert len(x) > 50
    doc, xc, yc = points(work, "--background", spec)
    got = json.loads(run("node", str(ROOT / "tests" / "trace_fondo_wasm_node.js"), str(work / "pkg"), json.dumps({"x": x, "y": y, "params": params})).stdout)
    assert xc == x and got["ok"] == 1 and got["y"] == yc
    assert doc["evidence"]["background"]["applied"] is True


def test_no_background_is_zero_in_the_wasm(work):
    _, x, y = points(work)
    got = json.loads(run("node", str(ROOT / "tests" / "trace_fondo_wasm_node.js"), str(work / "pkg"), json.dumps({"x": x, "y": y, "params": [0, 1, None, 0, 0, 0, 0]})).stdout)
    assert got["ok"] == 0
