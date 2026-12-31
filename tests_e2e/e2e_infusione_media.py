"""A direct infusion as one mean spectrum: the export names its scans and its precursor as the CLI does, the tree marks the node that the cells show, a file of one
scan draws its point, a file of MS2 scans only shows them although its menu rounds the precursor. Invented numbers."""
# covers: mzlab/web/infusione.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from lib import *
from lib_hr import ds
OUT = HERE / "shots" / "infusion_mean_tmp"; OUT.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng(7)
PREC = 250.1734          # 0.027 from the 250.2 of the menu: further than the ppm of the file
MS1 = [(PREC, 1e6), (251.1767, 1.5e5), (301.1410, 4e5)]
MS2 = [(120.0808, 5e4), (175.1077, 9e4), (PREC, 2e4)]


def scan(i, ions, rt, **kw):
    mz = np.array([m for m, _ in ions]) * (1 + rng.normal(0, 1.5e-6, len(ions)))
    return ds._spec(i, rt, mz, np.array([a for _, a in ions]) * rng.normal(1, .05, len(ions)), **kw)


def ms1(i, rt): return scan(i, MS1, rt, filt="FTMS + p NSI Full ms [100.0000-600.0000]")
def ms2(i, rt): return scan(i, MS2, rt, level=2, prec=PREC, ce=30, iso=(249.7, 250.7), filt=f"FTMS + p NSI Full ms2 {PREC}@hcd30.00 [50.0000-265.0000]")


ds._write(OUT / "syringe.mzML", [ms1(i, .01 * (i + 1)) for i in range(40)] + [ms2(40 + i, .41 + .01 * i) for i in range(60)], [])
ds._write(OUT / "one_scan.mzML", [ms1(0, .01)], [])
ds._write(OUT / "ms2_only.mzML", [ms2(i, .01 * (i + 1)) for i in range(30)], [])
EXPORT = """async () => { const p = E.panels.find(q => q.type === 'spec'), d = await WORKFLOW.windowSpecData(p);
  return { sid: String(d.sid), n: p._a.data[0].d.scans, near: p._a.data[0].d.mz.filter(m => Math.abs(m - %s) < 0.01).length,
    text: (await WORKFLOW.engineExport('mgf', { lr: d.isLr }, [d.spec])).text }; }""" % PREC


def opened(r, p, name):
    pg = r.page(p, viewport={"width": 1440, "height": 900})
    pg.set_input_files("#pick", str(OUT / name)); pg.click("text=Load data"); ready(pg, 120000)
    wait_for_js(pg, "E.panels.some(q => q.type === 'spec' && q._a?.data?.[0]?.d.mz.length)", 60000)
    return pg


def pepmass(text): return float(next(ln for ln in text.splitlines() if ln.startswith("PEPMASS=")).split("=")[1].split()[0])


r = Run(port=free_port(), wd="/tmp/wd_infusion_mean")
try:
    with sync_playwright() as p:
        pg = opened(r, p, "syringe.mzML")
        x = pg.evaluate(EXPORT)
        assert x["n"] == 60 and x["near"] == 1, x          # one line per ion, however the 3 ppm cells fall
        assert x["sid"] == "41-100" and "41-100" in x["text"] and abs(pepmass(x["text"]) - PREC) < 1e-3, x
        drawer(pg, "alb"); pg.wait_for_selector("#inf-tree tbody tr", timeout=30000)
        on = pg.evaluate("[...document.querySelectorAll('#inf-tree tbody tr[aria-selected=true]')].map(t => 'msn:' + t.dataset.id)")
        assert on == [pg.evaluate("E.panels.find(q => q.type === 'spec').filt")], on
        print("ok the mean of a node: its scans, its precursor, its row in the tree")

        pg = opened(r, p, "ms2_only.mzML")
        x = pg.evaluate(EXPORT)
        assert x["n"] >= 1 and x["near"] == 1 and abs(pepmass(x["text"]) - PREC) < 1e-3, x
        print("ok a file of MS2 scans only shows and exports them")

        pg = opened(r, p, "one_scan.mzML")
        wait_for_js(pg, "E.panels[0]._a?.sr?.length === 1")
        inked = pg.evaluate("""() => { const p = E.panels[0], a = p._a, s = a.sr[0], c = p.cv, k = c.width / c.clientWidth, x = a.X(s.x[0]), y = a.Y(a.U(s, s.ys[0]));
          const d = c.getContext('2d').getImageData(Math.round((x + 1) * k), Math.round((y - 4) * k), Math.round(4 * k), Math.round(8 * k)).data; let n = 0;
          for (let i = 0; i < d.length; i += 4) if (d[i + 3] > 100 && d[i + 2] - d[i] > 60) n++; return n; }""")
        assert inked >= 3, inked          # the ring of the point, beside the cursor line
        print("ok a trace of one scan is a point")
        assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
finally: r.close()
