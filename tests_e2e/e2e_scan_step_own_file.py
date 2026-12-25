"""Two files with different scan rates: a click and a double click in the TIC show one scan of the file, whatever the order of the files in the list. The width of the time window
is the scan interval of the clicked file, not of the first file. Invented numbers: scan i of each file has the height 1000 (i + 1) at one m/z, so the height says which scan it is."""
# covers: mzlab/web/eventi.js, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds
D = Path("/tmp/scan_step_e2e"); D.mkdir(exist_ok=True)
RATES, AT = {"slow": (.1, 100), "fast": (.01, 1000)}, {"slow": 5, "fast": 3}      # a click on the cursor line would take the line: each file has its own time
for name, (dt, n) in RATES.items():
    ds._write(D / f"{name}.mzML", [ds._spec(i, round(dt * (i + 1), 5), np.array([150.1, 200.2]), np.array([1000. * (i + 1), 5e4])) for i in range(n)], [])
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
r = Run(port=9304, wd="/tmp/wd_scan_step")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 1100})
        pg.set_input_files("#pick", [str(D / f"{n}.mzML") for n in RATES]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 2", 60000)
        def at(name, double):
            """The spectrum of a click in the TIC of one file: [number of scans, height at the first m/z, the time in its header]."""
            pg.evaluate("n => { setVisOf(E.files, true); STATO.file(E.files.find(f => f.file === n).k, 'file'); }", f"{name}.mzML"); ready(pg)
            b = pg.evaluate("([n, t]) => { const p = E.panels.find(q => q.type === 'chrom'), a = p._a, r = p.cv.getBoundingClientRect(), s = a.sr.find(q => E.files[q.k].file === n); return [r.x + a.X(t), r.y + a.Y(s.y[nearIdx(s.x, t)]) + 2]; }", [f"{name}.mzML", AT[name]])
            (pg.mouse.dblclick if double else pg.mouse.click)(*b); hold(pg, 500); ready(pg)
            f, n, y, t = pg.evaluate("(() => { const s = E.panels.filter(q => q.type === 'spec' && q.link != null).at(-1), d = s._a.data[0]; return [d.f.file, d.d.scans, d.d.y[0], s.el.querySelector('.rtl').textContent]; })()")
            assert f == f"{name}.mzML", f
            return n, y, t
        def one_scan(double):
            for name, (dt, _) in RATES.items():
                n, y, t = at(name, double)
                assert n == 1 and y % 1000 == 0 and abs(y / 1000 - AT[name] / dt) <= max(1, .06 / dt) and "-" not in t, (name, n, y, t)
        for order in ("slow", "fast"):
            step(f"a click is one scan, {order} file first", lambda: one_scan(False))
            step(f"a double click is one scan, {order} file first", lambda: one_scan(True))
            pg.evaluate("reorderFiles(E.files.at(-1).k, E.files[0].k, true)"); ready(pg)
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
