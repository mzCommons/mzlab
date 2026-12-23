"""The text files the page writes: a name that starts like a formula gets the leading ' of the engine (csv_safe, #4920) in every CSV, and an exported MS2 keeps the charge its file states."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
WEB, JS = ROOT / "mzlab" / "web", ROOT / "TP_Mine" / "js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def node(code):
    p = subprocess.run(["node", "-e", code], check=True, capture_output=True, encoding="utf-8")
    return json.loads(p.stdout)


def test_target_screening_csv():
    m = {"id": "=1", "name_en": "=SUM(A1), x", "neutral_formula": "C2H6O", "adduct": "[M+H]+", "target_mz": 47.05, "observed_mz": 47.05, "ppm_error": -1, "rt_apex": 1, "rt_start": 1, "rt_end": 1,
         "height": 1, "area": 1, "sn_ratio": 1, "isotope_score": None, "ms2_matched": False, "proposal": "-", "motif": 'a "b"'}
    row = node(f"const L = require({str(WEB / 'liste-target-core.js')!r}); console.log(JSON.stringify(L.csvExport([{json.dumps(m)}])))").splitlines()[2]
    assert row.startswith("'=1,\"'=SUM(A1), x\",C2H6O,[M+H]+,47.05000,47.05000,-1.00,")
    assert row.endswith(",false,'-,\"a \"\"b\"\"\"")


def test_mass_calibration_csv():
    fn = re.search(r"^function csv\(f, file\) \{.*?^\}", (WEB / "masscal.js").read_text(encoding="utf-8"), re.S | re.M).group(0)
    p = {"name": "+ion", "mz": 100, "err_ppm": -1, "scans": 2, "intensity": 5, "rt": 1}
    out = node(f"{fn}; console.log(JSON.stringify(csv({{ points: [{json.dumps(p)}] }}, '=a.mzML')))")
    assert out.splitlines()[1] == "\"'=a.mzML\",\"'+ion\",100.000000,99.999900,-1.000,2,5,1.000"


def test_view_csv_of_the_transformation_products():
    cell = re.search(r"const cell = \(.*?\) => (\{ let s = .*?\}); ", (JS / "42_tp_table.js").read_text(encoding="utf-8")).group(1)
    got = node(f"const cell = v => {cell}; console.log(JSON.stringify(['=x;y', '-0.5', -0.5, '+', '@a', 'a\\rb'].map(cell)))")
    assert got == ["\"'=x;y\"", "-0.5", "-0.5", "+", "'@a", '"a\rb"']


@pytest.mark.parametrize("table,charge", [("{ z: [null, 2], idx: new Map([[4, 0], [9, 1]]) }", 2), ("{ z: [null, null], idx: new Map([[4, 0], [9, 1]]) }", 1), ("null", 1)])
def test_an_exported_spectrum_keeps_its_charge(table, charge):
    code = f"""globalThis.window = globalThis; globalThis.DDA = {{ ready: () => ({table}) }};
require({str(WEB / 'workflow.js')!r});
const s = WORKFLOW.extractSpecData({{ k: 0, sid: 9, _a: {{ data: [{{ f: {{ file: "a.mzML", polarity: "positive" }}, d: {{ mz: [100], y: [5], scan: {{ rt: 1, prec: 400.2 }} }} }}] }} }});
console.log(JSON.stringify(s.spec.charge));"""
    assert node(code) == charge


@pytest.mark.parametrize("scan,table,want", [
    ("{ sid: 9, no: 812, rt: 1, prec: 400.2 }", "null", 812),                          # the scan record of the panel
    ("{ rt: 1, prec: 400.2 }", "{ no: [5, 812], idx: new Map([[4, 0], [9, 1]]) }", 812),   # the DDA table of the file
    ("{ rt: 1, prec: 400.2 }", "null", 10),                                             # no number known: the row, from 1
])
def test_an_exported_spectrum_carries_the_scan_number_of_the_file(scan, table, want):
    code = f"""globalThis.window = globalThis; globalThis.DDA = {{ ready: () => ({table}) }};
require({str(WEB / 'workflow.js')!r});
const s = WORKFLOW.extractSpecData({{ k: 0, sid: 9, _a: {{ data: [{{ f: {{ file: "a.mzML", polarity: "positive" }}, d: {{ mz: [100], y: [5], scan: {scan} }} }}] }} }});
console.log(JSON.stringify([s.sid, s.spec.sid]));"""
    assert node(code) == [want, want]


@pytest.mark.parametrize("scan,want", [("{ rt: 1, prec: 400.2, ion: 401.2 }", 401.2), ("{ rt: 1, prec: 400.2 }", 400.2)])
def test_an_exported_spectrum_carries_the_isolated_ion(scan, want):
    code = f"""globalThis.window = globalThis;
require({str(WEB / 'workflow.js')!r});
const s = WORKFLOW.extractSpecData({{ k: 0, sid: 9, _a: {{ data: [{{ f: {{ file: "a.mzML", polarity: "positive" }}, prec: null, d: {{ mz: [100], y: [5], scan: {scan} }} }}] }} }});
console.log(JSON.stringify(s.spec.prec));"""
    assert node(code) == want


def test_the_export_of_a_panel_writes_every_spectrum_with_its_precursor():
    """A low-resolution file with no precursor chosen: one spectrum for each precursor, a mean of the window, one of them with no peak."""
    code = f"""globalThis.window = globalThis; globalThis.I18N = {{ t: k => k }}; let seen = null;
globalThis.LIB = {{ call: async (_c, m) => {{ seen = JSON.parse(m.spectra).spectra; return {{ text: '{{"text":"T","warnings":[]}}' }}; }} }};
globalThis.dl = (name, text) => console.log(JSON.stringify([name, text, seen.map(s => [s.sid, s.prec, s.peaks.length])]));
require({str(WEB / 'workflow.js')!r});
// the scan table: 24 scans between 1 and 2 min, the two precursors in turn; the export names the scans each mean holds
const row = [...Array(24).keys()]; globalThis.J = async () => ({{ rt: row.map(i => 1 + i / 24), no: row.map(i => i + 1), prec: row.map(i => (i % 2 ? 400 : 200)) }});
const f = {{ k: 0, file: "a.mzML", polarity: "positive" }}, s = (prec, y, scans) => ({{ f, prec, multi: true, d: {{ mz: [100, 120], y, scans }} }});
WORKFLOW.exportSpectrumMgf({{ k: 0, level: 2, prec: "", r0: 1, r1: 2, _a: {{ data: [s(200, [5, 0], 12), s(300, [0, 0], 12), s(400, [1, 2], 12)] }} }});"""
    assert node(code) == ["a.mzML_2_spectra.mgf", "T", [["1-23", 200, 1], ["2-24", 400, 2]]]


def test_the_mean_of_a_window_states_the_precursor_and_charge_of_its_scans():
    """High resolution: the menu names the precursor with one decimal, the record keeps the mass and the charge of the scan table."""
    code = f"""globalThis.window = globalThis; globalThis.HR = {{ isHr: () => true }};
globalThis.J = async u => (/scanlist/.test(u) ? {{ sid: [0, 1, 2], rt: [1, 1.1, 1.2], no: [1, 2, 3], prec: [250.1734, 250.1734, 260.4] }} : {{ sid: [0, 1, 2], z: [2, 2, 1] }});
require({str(WEB / 'workflow.js')!r});
const f = {{ k: 0, file: "a.mzML", polarity: "positive" }}, of = (d, p) => WORKFLOW.windowSpecData({{ k: 0, level: 2, prec: 250.2, ...p, _a: {{ data: [{{ f, prec: 250.2, d: {{ mz: [100], y: [1], ...d }} }}] }} }});
Promise.all([of({{ scans: 2 }}, {{ r0: 0.9, r1: 1.3 }}), of({{ scans: 1, sid: 1 }}, {{}})]).then(l => console.log(JSON.stringify(l.map(x => [x.sid, x.spec.prec, x.spec.charge]))));"""
    assert node(code) == [["1-2", 250.1734, 2], [2, 250.1734, 2]]


def test_the_export_of_all_ms2_carries_the_scan_numbers_of_the_file():
    code = f"""globalThis.window = globalThis; const seen = [];
globalThis.LIB = {{ call: async (_c, m) => {{ seen.push(...JSON.parse(m.spectra).spectra.map(s => s.sid)); return {{ text: '{{"text":"","warnings":[]}}' }}; }} }};
globalThis.dl = async (_n, pieces) => {{ for await (const _ of pieces); console.log(JSON.stringify(seen)); }};
require({str(WEB / 'workflow.js')!r});
WORKFLOW.exportQueriesMgf([{{ key: 9, no: 812, rt: 1, prec: 400.2, peaks: [[100, 5]] }}, {{ key: 10, rt: 1, prec: 400.2, peaks: [[100, 5]] }}], {{ file: "a.mzML" }});"""
    assert node(code) == [812, 11]
