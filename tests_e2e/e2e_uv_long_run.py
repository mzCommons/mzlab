"""UV detector of a long run (more rows than the map keeps, so the matrix of the map is a mean over blocks of rows) whose absorbance drifts below zero, as in a
solvent gradient: the UV spectrum is the one of the row asked for, equal to `api/uvspec`; an arrow key moves the cursor one point where the trace is below zero;
a click between two mass scans stays where it is; the RT-λ map does not colour absorbance below zero like a peak; «Align DAD and mass» sends the linked UV spectrum to the DAD time now under the cursor line.
Synthetic file (tools/dati_sintetici_uv.py)."""
# covers: mzlab/web/uv-spettro.js, mzlab/web/pannelli.js, mzlab/web/grafici.js, mzlab/web/mappa-render.js, mzlab/web/visualizza.js, mzlab/web/eventi.js
import os
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici_uv as du

ROWS, MINUTES, NARROW = 5000, 20.0, 9.0         # one row every 0.004 min; the map keeps 2000 rows at most: blocks of three
flat = du.uv_matrix


def drifting(times, wl, seed):
    """The bands of the synthetic run, one more compound as narrow as a block of rows, and a solvent whose absorbance goes far below zero at short wavelengths."""
    t, w = np.asarray(times, float), np.asarray(wl, float)
    m = flat(times, wl, seed) + 500 * np.outer(np.exp(-0.5 * ((t - NARROW) / 0.01) ** 2), np.exp(-0.5 * ((w - 270) / 10) ** 2))
    return (m - 1500 * np.outer(np.clip(t / MINUTES, 0, 1), np.exp(-0.5 * ((w - 190) / 8) ** 2))).astype("<f4")


C = "E.panels.find(q => q.type === 'chrom' && q.kind === 'pda')"
U = "E.panels.find(q => q.uv)"
FILE = Path(tempfile.mkdtemp(prefix="uv_long_")) / "long.mzML"
du.uv_matrix = drifting
times, wl = du.write(FILE, n_uv=ROWS, n_wl=121, n_scans=120, n_peaks=40, minutes=MINUTES)
mat = drifting(times, wl, 1)
row = lambda rt: int(np.argmin(np.abs(times - rt)))


def spot(pg, panel, x):
    pg.evaluate(f"{panel}.cv.scrollIntoView({{ block: 'center' }})"); frames(pg, 3)
    return pg.evaluate(f"(() => {{ const p = {panel}, b = p.cv.getBoundingClientRect(), a = p._a; return [b.x + a.X({x}), b.y + M.t + (a.H - M.t - M.b) / 2]; }})()")


r = Run(port=free_port(), wd="/tmp/wd_uv_long_run")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1440, "height": 900})
        stage(pg, [FILE]); open_first(pg)
        pick_kind(pg, "pda"); ready(pg); wait_for_js(pg, f"!!({C} && {C}._a)")
        assert pg.evaluate("getMap(0, 'pda', '').then(m => [m.agg, m.nrt < 2001])") == ["mean", True]        # the case of this test

        pg.mouse.dblclick(*spot(pg, C, NARROW))
        wait_for_js(pg, f"{U}?._a?.uvd && Math.abs({U}._a.uvd.rt - {NARROW}) < 0.015")
        got = pg.evaluate(f"({{ y: {U}._a.uvd.y, n: {U}._a.uvd.n, rt: {U}._a.uvd.rt }})")
        assert got["n"] == 1 and np.allclose(got["y"], mat[row(got["rt"])], atol=1e-3), (got["n"], got["rt"], max(got["y"]))
        print("the UV spectrum of a long run is the row asked for, not a mean of its neighbours OK")

        at = 14.0
        assert mat[row(at) - 9:row(at) + 9].sum(axis=1).max() < 0          # the total trace is below zero there
        pg.mouse.click(*spot(pg, C, at)); wait_for_js(pg, f"Math.abs({C}.cur - {at}) < 0.1")
        wait_for_js(pg, f"Math.abs({U}._a.uvd.rt - {C}.cur) < 0.005")
        pg.evaluate("(() => { window._ns = nearScan; window._nsN = 0; window.nearScan = async (k, x) => (window._nsN++, { rt: x + 0.08 }); })()")      # what a high-resolution file with a slow cycle answers
        pg.mouse.click(*spot(pg, C, at + 0.5)); wait_for_js(pg, "window._nsN === 1"); frames(pg, 10); ready(pg)
        assert abs(pg.evaluate(f"{C}.cur") - at - 0.5) < 0.02 and abs(pg.evaluate(f"{U}._a.uvd.rt") - at - 0.5) < 0.02, pg.evaluate(f"[{C}.cur, {U}._a.uvd.rt]")
        pg.evaluate("window.nearScan = window._ns")
        print("a click on the UV trace stays there, not at the nearest mass scan OK")
        a = pg.evaluate(f"{C}.cur"); pg.keyboard.press("ArrowRight"); wait_for_js(pg, f"{C}.cur !== {a}")
        b = pg.evaluate(f"{C}.cur"); assert 0 < b - a < 0.009, (a, b)
        pg.keyboard.press("ArrowLeft"); wait_for_js(pg, f"{C}.cur < {b}"); assert b - pg.evaluate(f"{C}.cur") < 0.005
        print("an arrow key moves one point where the absorbance is below zero OK")

        wait_for_js(pg, f"Math.abs({U}._a.uvd.rt - {C}.cur) < 0.003")
        pg.evaluate(f"{C}.pdaDelay = 0.5; ctl({C}); {C}.el.querySelector('[data-o=pdaAlign]').click()")
        wait_for_js(pg, f"DISP.pdaShift({C}) === 0.5 && Math.abs({U}._a.uvd.rt - ({C}.cur - 0.5)) < 0.003")
        pg.evaluate(f"{C}.el.querySelector('[data-o=pdaAlign]').click()")
        wait_for_js(pg, f"DISP.pdaShift({C}) === 0 && Math.abs({U}._a.uvd.rt - {C}.cur) < 0.003")
        print("aligned with the mass, the UV spectrum stays the one under the cursor line OK")

        pg.click("#np-map"); ready(pg); wait_for_js(pg, "E.files[0]._pdaMap === true")
        pg.select_option("body select[data-o=mapKind]", "pda"); ready(pg)
        wait_for_js(pg, "E.panels.find(q => q.type === 'map')?._a?.pda && !!E.panels.find(q => q.type === 'map')._img")
        # read from a scratch canvas made for readback: several getImageData on the page's own canvas make Chromium log a warning, an error for lib.Run
        px = pg.evaluate("""() => { const m = E.panels.find(q => q.type === 'map')._img, n = m.off.width, h = m.off.height;
          const g = Object.assign(document.createElement('canvas'), { width: n, height: h }).getContext('2d', { willReadFrequently: true }); g.drawImage(m.off, 0, 0);
          const at = (rt, nm) => [...g.getImageData(Math.round(rt / 20 * (n - 1)), h - 1 - (nm - 190), 1, 1).data]; return { floor: at(1, 300), below: at(18, 192), peak: at(6.4, 280), ref: m.ref }; }""")
        far = lambda a, b: max(abs(x - y) for x, y in zip(px[a], px[b]))
        assert far("below", "floor") < 8 and far("peak", "floor") > 100, px
        print("the RT-λ map leaves absorbance below zero at the floor of the colours OK")
finally:
    r.close()
r.report()
