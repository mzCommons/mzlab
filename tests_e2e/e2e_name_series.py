"""Concentrations read from the names of a series: Cal1_10ppb, Cal2_50ppb and Cal3_100ppb are 10, 50 and 100 ppb in the sample table and in the open files,
also when a file of the series is added later; a QC with a concentration is a QC (synthetic files, built site with the Rust engine).
Run from the repo root: python3 tests_e2e/e2e_name_series.py"""
# covers: mzlab/web/ruoli-carica.js, mzlab/web/shell.js, mzlab/web/sfumature.js
import sys, os, shutil, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split("\n")[:12])[:1400]))

tmp = tempfile.mkdtemp(prefix="name_series_")
NAMES = ["Cal1_10ppb.mzML", "Cal2_50ppb.mzML", "QC_20ppb.mzML", "Cal3_100ppb.mzML"]
for i, n in enumerate(NAMES):
    ds.mrm(Path(tmp) / n, 1e4 * (i + 1), np.random.default_rng(80 + i), 1)
TABLE = "() => Object.fromEntries(ST.files.map(f => [f.name, [RUOLI.roleOf(f), f.type === 'standard' ? f.conc * CU[ST.unit][1] * 1e3 : null]]))"
OPEN = "() => Object.fromEntries(E.files.map(f => [f.file, f.type === 'standard' && f.conc != null ? +(f.conc * concFactor(f.cunit) * 1e3).toPrecision(6) : null]))"
r = Run(port=8874, wd=os.path.join(tmp, "wd"))
def settle(pg, n):
    pg.wait_for_function(f"typeof E !== 'undefined' && E.files.length >= {n} && E.pending.length === 0 && RUOLI.busy() === 0", timeout=120000); frames(pg, 3)
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [os.path.join(tmp, n) for n in NAMES[:3]])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 3", timeout=120000)
        if pg.locator("#opbtn").is_visible(): pg.click("#opbtn")
        settle(pg, 3)
        def qc():
            assert pg.evaluate(TABLE)["QC_20ppb.mzML"][0] == "qc", pg.evaluate(TABLE)
        step("a QC with a concentration in its name is a QC", qc)
        def series():
            pg.click("#addf"); pg.set_input_files("#pick", [os.path.join(tmp, NAMES[3])])
            settle(pg, 4)
            wait_for_js(pg, "E.files.some(f => f.file === 'Cal1_10ppb.mzML' && f.conc * concFactor(f.cunit) > 0.0099)")
            t, o = pg.evaluate(TABLE), pg.evaluate(OPEN)
            want = {"Cal1_10ppb.mzML": 10, "Cal2_50ppb.mzML": 50, "Cal3_100ppb.mzML": 100}
            assert {k: round(v[1], 6) for k, v in t.items() if v[0] == "std"} == want, t
            assert {k: v for k, v in o.items() if v is not None} == want, o
        step("the first number of the names counts the files: 10, 50 and 100 ppb in the table and in the open files", series)
        def shades():
            # 5 ppm is above 50 ppb: a palette with a shade per level follows the concentration, not the number written
            got = pg.evaluate("""() => { const of = n => E.files.find(f => f.file === n), a = of('Cal1_10ppb.mzML'), b = of('Cal2_50ppb.mzML'), c = of('Cal3_100ppb.mzML');
                UIP.palAuto = false; UIP.pal = 'time'; E.files.forEach(f => { f.colorSet = false; }); paintFiles(); const before = [a, b, c].map(f => f.color);
                c.conc = 5; c.cunit = 'mg/L'; a.conc = 10; a.cunit = b.cunit = '\u00b5g/L'; b.conc = 50; paintFiles(); return [before, [a, b, c].map(f => f.color)]; }""")
            assert len(set(got[0])) == 3 and got[0] == got[1], got
        step("the shades of the standards follow the concentration when the units differ", shades)
finally:
    r.close(); r.report(); shutil.rmtree(tmp, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
