"""The lock mass check in the site: `mass_accuracy` of the hr .wasm (through Node, the call rust-masscal.js makes for «Check calibration» over the .mzidx of OPFS) gives the
bytes of `mzlab-cli raw masscal` on an invented file whose every scan holds ions of the lab list at +3 ppm and whose method record declares an invented lock mass (the app leg is
crates/mzlab-desktop/tests/parity_masscal.rs).
Skipped without cargo, wasm-bindgen or node on a local machine; fails in CI (wasm_leg)."""
import base64
import html
import json
import re
import struct
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
LIST = ROOT / "mzlab" / "web" / "contaminanti.json"
HR = "detect,proofs,finder_edge,flow_ms2"
PAGE = {"search_ppm": 20, "min_intensity": 10000, "min_refs": 3, "model": "linear_mz_rt"}
# an invented lock mass, under the keys the Thermo and Waters readers write (`ms.calibration.lock_mass`)
LOCK = {"mz": [321.0987], "tolerance_ppm": 5}
METHOD = {"schema": "method/1", "ms": {"calibration": {"lock_mass": LOCK}}}

pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def ions():
    """Up to eight [M+H]+ ions of the list between m/z 150 and 900, at least 2 Da apart (as the Rust tests pick them)."""
    items = [i for l in json.loads(LIST.read_text(encoding="utf-8"))["lists"] for i in l["items"]]
    all_ = sorted(i["mz"] for i in items if i.get("z") == 1 and i.get("pol") == 1 and i.get("adduct") == "[M+H]+" and 150 <= i["mz"] < 900)
    far = []
    for m in all_:
        if not far or m - far[-1] >= 2.0:
            far.append(m)
    return far[::max(len(far) // 8, 1)][:8]


def b64(values):
    return base64.b64encode(struct.pack(f"<{len(values)}d", *values)).decode()


def mzml():
    mz = [m * (1 + 3e-6) for m in ions()]
    arr = lambda acc, v: (f'<binaryDataArray encodedLength="{len(b64(v))}"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/>'
                          f'<cvParam cvRef="MS" accession="{acc}" name=""/><binary>{b64(v)}</binary></binaryDataArray>')
    scans = "".join(
        f'<spectrum index="{i}" id="scan={i + 1}" defaultArrayLength="{len(mz)}"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/>'
        f'<cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/>'
        f'<cvParam cvRef="MS" accession="MS:1000512" name="filter string" value="FTMS + p ESI Full ms [50.00-1000.00]"/>'
        f'<scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{1 + i * 0.1}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList>'
        f'<binaryDataArrayList count="2">{arr("MS:1000514", mz)}{arr("MS:1000515", [1e6] * len(mz))}</binaryDataArrayList></spectrum>' for i in range(20))
    return f'<?xml version="1.0" encoding="utf-8"?><mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="s"><userParam name="mzLab method/1" value="{html.escape(json.dumps(METHOD))}"/><spectrumList count="20">{scans}</spectrumList></run></mzML>'


@pytest.fixture(scope="module")
def made(tmp_path_factory):
    d = tmp_path_factory.mktemp("masscal")
    (d / "in").mkdir()
    (d / "in" / "s.mzML").write_text(mzml(), encoding="utf-8")
    plan = {"format": "mzflow/2", "inputs": [{"name": "s.mzML", "type": "mzml"}], "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:s.mzML"]}}]}
    (d / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
    cli("flow", "run", str(d / "plan.json"), "--in", str(d / "in"), "--out", str(d / "out"))
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "pkg"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--no-default-features", "--features", HR)))
    return d


def carried(d):
    """The `method/1` the mzML carries (`userParam mzLab method/1`), the document the page's `lr_metodo` gives rust-masscal.js."""
    m = re.search(r'userParam name="mzLab method/1" value="([^"]*)"', (d / "in" / "s.mzML").read_text(encoding="utf-8"))
    return html.unescape(m.group(1))


def web(d, params, method=""):
    return run("node", str(ROOT / "tests" / "masscal_wasm_node.js"), str(d / "pkg"), json.dumps(params), "s.mzML", str(d / "out" / "idx-s.mzidx"), str(LIST), method).stdout


@pytest.mark.parametrize("ppm", [None, 10])
def test_the_wasm_and_the_cli_write_the_same_bytes(made, ppm):
    params = {**PAGE, **({"search_ppm": ppm} if ppm else {})}
    native = cli("raw", "masscal", str(made / "in" / "s.mzML"), *(["--set", f"search_ppm={ppm}"] if ppm else [])).stdout.rstrip("\n")
    got = web(made, params, carried(made))
    assert not got.startswith("ERROR"), got
    assert got == native
    doc = json.loads(got)
    assert doc["format"] == "massacc/1" and doc["params"]["search_ppm"] == params["search_ppm"]
    assert doc["files"][0]["lock_mass"] == LOCK
    assert '"scans":20' in got


def test_without_a_method_record_the_lock_mass_is_null(made):
    doc = json.loads(web(made, PAGE))
    assert doc["files"][0]["lock_mass"] is None
