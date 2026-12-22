"""PFAS evidence in the browser: `flow_pfas_features`, `flow_pfas_ms2` and `flow_pfas_join` of the `formula` .wasm (crates/mzlab-feat-wasm, feature flow_formula; through Node, as rust-pfas.js
calls them) give the bytes of `mzlab-cli table pfas` on the same invented feature table and the same invented negative-ion MS2 (plain Python, no instrument data). The numbers themselves are tested in
crates/mzlab-feat/tests/pfas.rs. Skipped on a machine without cargo, wasm-bindgen or node; in CI (GITHUB_ACTIONS) a missing tool FAILS `test_the_tools_are_there_in_ci`."""
import base64
import json
import struct
from pathlib import Path

import pytest
from cargo_util import build, cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()

F, ELECTRON, PREC = 18.99840316273, 0.000548579909, 412.9664
TABLE = "id,mz,rt\n1,412.9664,5.0\n2,301.1234,3.0\n3,416.97982,5.0\n"      # 3: the ion 1 with four 13C


def anion(n):
    return n * 12.0 + (2 * n + 1) * F + ELECTRON


def b64(values):
    return base64.b64encode(struct.pack(f"<{len(values)}d", *values)).decode()


def scan(i, level, rt, peaks):
    mz, y = [p[0] for p in peaks], [p[1] for p in peaks]
    prec = f'<precursorList count="1"><precursor><selectedIonList count="1"><selectedIon><cvParam cvRef="MS" accession="MS:1000744" name="selected ion m/z" value="{PREC}"/></selectedIon></selectedIonList></precursor></precursorList>' if level == 2 else ""
    arr = lambda acc, name, v: (f'<binaryDataArray encodedLength="{len(b64(v))}"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/>'
                                f'<cvParam cvRef="MS" accession="{acc}" name="{name}"/><binary>{b64(v)}</binary></binaryDataArray>')
    return (f'<spectrum index="{i}" id="scan={i + 1}" defaultArrayLength="{len(mz)}"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="{level}"/>'
            f'<cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="MS:1000129" name="negative scan"/>'
            f'<scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{rt}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList>{prec}'
            f'<binaryDataArrayList count="2">{arr("MS:1000514", "m/z array", mz)}{arr("MS:1000515", "intensity array", y)}</binaryDataArrayList></spectrum>')


def mzml():
    rich = [(anion(1), 30.0), (anion(2), 40.0), (anion(3), 100.0), (anion(4), 60.0), (PREC - 43.98983, 80.0)]
    scans = [scan(0, 1, 5.0, [(PREC, 1e6)]), scan(1, 2, 5.05, [(anion(1), 40.0), (250.1234, 100.0)]), scan(2, 2, 5.10, rich)]
    return ('<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="pfas"><spectrumList count="3">' + "".join(scans) + "</spectrumList></run></mzML>")


@pytest.fixture(scope="module")
def made(tmp_path_factory):
    d = tmp_path_factory.mktemp("pfas")
    (d / "t.csv").write_text(TABLE, encoding="utf-8")
    (d / "s.mzML").write_text(mzml(), encoding="utf-8")
    pkg = d / "pkg"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(pkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_formula")))
    build("-p", "mzlab-cli")
    return d, pkg


def web(made, params=None):
    d, pkg = made
    return run("node", str(ROOT / "tests" / "pfas_wasm_node.js"), str(pkg), json.dumps(params or {}), str(d / "t.csv"), str(d / "s.mzML")).stdout


def test_the_wasm_and_the_cli_write_the_same_bytes(made):
    d, _ = made
    native = cli("table", "pfas", str(d / "t.csv"), "--ms2", str(d / "s.mzML"), "--json").stdout.rstrip("\n")
    got = web(made)
    assert not got.startswith("ERROR"), got
    assert got == native
    doc = json.loads(got)
    assert doc["format"] == "pfas/1" and doc["features"][0]["formula"] == "C8F15O2"
    assert doc["features"][0]["ms2"]["scan"] == 3 and doc["features"][1]["ms2"] is None
    assert len(doc["choices"]) >= 3


def test_a_given_parameter_gives_the_same_bytes_on_both_sides(made):
    d, _ = made
    native = cli("table", "pfas", str(d / "t.csv"), "--ms2", str(d / "s.mzML"), "--set", "min_rel=50", "--json").stdout.rstrip("\n")
    got = web(made, {"min_rel": 50})
    assert got == native and json.loads(got)["params"]["min_rel"] == 50
