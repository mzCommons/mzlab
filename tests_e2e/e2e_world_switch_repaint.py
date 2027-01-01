# covers: mzlab/web/sim-ui.js
# e2e_world_switch_repaint: a switch of resolution reopens the files one by one, and the count of the ions of each MRM file (SIMUI.mark) must not rebuild the sample
# table once per file while they arrive (with hundreds of rows that took a minute). Synthetic files (tools/dati_sintetici.py). Needs the site and the .wasm.
import os, sys, tempfile, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import numpy as np
import dati_sintetici as ds
from pathlib import Path
N = 12
step = steps = Steps()
# every rebuild of the sample table asked by SIMUI.mark while files are still being opened
COUNT = """() => { window.__early = 0; const f = window.renderFiles; window.renderFiles = function () { if (OPENNOW.busy() > 0 && /\\bmark\\b/.test(new Error().stack)) window.__early++; return f.apply(this, arguments); }; }"""
d = Path(tempfile.mkdtemp(prefix="repaint_"))
mrm = []
for i in range(N):
    p = d / f"MRM_s{i:02d}.mzML"; ds.mrm(p, 1.0 + 0.1 * i, np.random.default_rng(20 + i), 1 + i); mrm.append(str(p))
hr = str(d / "HR_DDA-Exploris-t0.mzML"); ds.hr_dda(Path(hr), np.random.default_rng(3))
r = Run(port=9043, wd="/tmp/wd_repaint")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, mrm + [hr])
        def to(high):
            show_table(pg); pg.click("#hrmix-hr" if high else "#hrmix-lr")
            wait_for_js(pg, f"OPENNOW.busy() === 0 && UPBUSY === 0 && OPENNOW.world() === {'true' if high else 'false'}", 60000)
        def back():
            wait_for_js(pg, "OPENNOW.busy() === 0 && UPBUSY === 0 && OPENNOW.world() !== null", 60000)
            if pg.evaluate("OPENNOW.world()"): to(False)
            to(True); pg.evaluate(COUNT); to(False)
            wait_for_js(pg, f"E.files.filter(f => !f.gone && f.sim === 0).length === {N}")
            assert pg.evaluate("window.__early") == 0, pg.evaluate("window.__early")
            show_table(pg)
            assert pg.locator("#flist input[data-k=use]:checked").count() == N and pg.locator("#flist input[data-k=use]").count() == N + 1
        step("switching back to many MRM files does not rebuild the table at each file", back)
finally:
    r.close()
    shutil.rmtree(d, ignore_errors=True)
r.report()
for s in steps: print(" ", s)
