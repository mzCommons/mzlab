"""export.fbmn_bundle@1 in the browser: `flow_fbmn` of the flowtab .wasm on the synthetic table committed under crates/mzlab-feat/tests/data/group, an invented MGF (several scans for some rows, one for a row
that is not in the table) and the golden ionnet/1 text gives the three files of `mzlab-cli flow run`, byte for byte. Skipped without cargo, wasm-bindgen or node on a local machine; in CI it fails."""
import json
import shutil
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "crates" / "mzlab-feat" / "tests" / "data" / "group"

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def mgf() -> str:
    rec = lambda feature, inten, scan: (f"BEGIN IONS\nTITLE=a.{scan}\nPEPMASS=150.1\nRTINSECONDS=60.000\nSCANS={scan}\nMSLEVEL=2\nPRECURSOR_INTENSITY={inten:.1f}\nFEATURE_ID={feature}\n100.00000 5.0\nEND IONS\n")
    return "".join(rec(f, i, s) for f, i, s in [(1, 10, 5), (1, 40, 6), (2, 7, 8), (3, 9, 12), (99999, 1, 13)])


@pytest.fixture(scope="module")
def pkg(tmp_path_factory):
    d = tmp_path_factory.mktemp("flowtab")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", "flow_tab")))
    return d


def test_wasm_and_cli_write_the_same_three_files(pkg, tmp_path):
    d = tmp_path / "in"
    d.mkdir()
    shutil.copy2(DATA / "z2.mzfeat", d / "z2.mzfeat")
    shutil.copy2(DATA / "z2.json", d / "g.json")
    (d / "s.mgf").write_text(mgf(), encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": "z2.mzfeat", "type": "table"}, {"name": "s.mgf", "type": "spectra"}, {"name": "g.json", "type": "report"}],
            "steps": [{"id": "fb", "step": "export.fbmn_bundle@1", "in": {"table": "file:z2.mzfeat", "spectra": "file:s.mgf", "groups": "file:g.json"}}]}
    (tmp_path / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    out = tmp_path / "out"
    cli("flow", "run", str(tmp_path / "plan.json"), "--in", str(d), "--out", str(out))
    page = json.loads(run("node", str(ROOT / "tests" / "flowtab_fbmn_node.js"), str(pkg / "pkg"), str(d / "z2.mzfeat"), str(d / "s.mgf"), str(d / "g.json")).stdout)
    read = lambda n: (out / n).read_text(encoding="utf-8")
    assert page["quant"] == read("fb.fbmn.quant.csv")
    assert page["mgf"] == read("fb.fbmn.mgf")
    assert page["pairs"] == read("fb.fbmn.pairs.csv")
    assert page["quant"].startswith("row ID,row m/z,row retention time,")
    assert "SCANS=1\n" in page["mgf"] and "PEPMASS=150.1\n" in page["mgf"] and "PRECURSOR_INTENSITY=40.0" in page["mgf"] and "99999" not in page["mgf"]
    assert page["pairs"].startswith("ID1,ID2,EdgeType,Score,Annotation\n")
