"""Two MRM panels, a file with two compounds: a drag on a peak also integrates the other transition of the SAME precursor in the other panel, never a transition of
another compound nor a channel that was not measured in that window. The values are invented. Run from the repo root: python3 tests_e2e/e2e_mrm_two_panels.py"""
# covers: mzlab/web/picchi.js, mzlab/web/integra-clic.js
import os, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from lib import *
import numpy as np
import dati_sintetici as ds
from pathlib import Path
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
# (Q1, Q3, name, apex, first and last minute): the last channel has the masses of the first in a later window
CH = [("300.1", "100.1", "Alpha quant", 3, 0, 8), ("300.1", "77.1", "Alpha qual", 3, 0, 8), ("410.2", "200.1", "Beta quant", 6, 0, 8), ("410.2", "180.1", "Beta qual", 6, 0, 8), ("300.1", "100.1", "Alpha isomer", 11, 10, 12)]
F = Path(tempfile.mkdtemp(prefix="mrm_two_")) / "two.mzML"
ds._write(F, [], [ds._chrom(i, f"SRM SIC Q1={q1} Q3={q3} polarity=positive name={n}", t, 10 + 5000 * ds._g(t, c, 0.06), yunit="number of detector counts")
                  for i, (q1, q3, n, c, a, b) in enumerate(CH) for t in [np.linspace(a, b, 480)]])
AQ, AL, BQ, BL, ISO = "300.1>100.1", "300.1>77.1", "410.2>200.1", "410.2>180.1", "300.1>100.1 #2"
r = Run(port=8894, wd="/tmp/wd_mrm_two_panels")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_input_files("#pick", [str(F)]); pg.click("text=Load data"); ready(pg)
        pg.click("#np-mrm"); wait_for_js(pg, "E.panels.filter(p => p.type === 'mrm' && p._a).length === 2", timeout=60000)
        def drag(first, second, t):
            """Shows `first` and `second` in the two panels, drags around the minute t in the first one, returns the ions integrated in each."""
            pg.evaluate("""async ([a, b]) => { const m = E.panels.filter(p => p.type === 'mrm'); m[0].tr = a; m[1].tr = b;
                for (const p of m) { p.ints = []; await draw(p); } m[0].cv.scrollIntoView({ block: 'center' }); }""", [first, second])
            wait_for_js(pg, "E.panels.filter(p => p.type === 'mrm').every(p => p._a && p._a.sr.length)"); frames(pg, 3)
            c = pg.evaluate("t => { const p = E.panels.find(p => p.type === 'mrm'), q = p.cv.getBoundingClientRect(); return [q.left + p._a.X(t - .4), q.left + p._a.X(t + .4), q.top + p._a.H / 2]; }", t)
            pg.mouse.move(c[0], c[2]); pg.mouse.down(); pg.mouse.move(c[1], c[2], steps=8); pg.mouse.up()
            wait_for_js(pg, "E.panels.find(p => p.type === 'mrm').ints.length === 1"); frames(pg, 3)
            return pg.evaluate("E.panels.filter(p => p.type === 'mrm').map(p => p.ints.map(i => i.ion))")
        def same():
            v = drag([AQ], [BQ, AL], 3); assert v == [[AQ], [AL]], v
        step("the other transition of the compound is integrated in the other panel", same)
        def other():
            v = drag([BQ], [AQ, AL], 6); assert v == [[BQ], []], v
        step("a panel that shows another compound gets nothing", other)
        def window():
            v = drag([AL], [ISO], 3); assert v == [[AL], []], v
        step("a channel not measured in that window gets nothing", window)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
