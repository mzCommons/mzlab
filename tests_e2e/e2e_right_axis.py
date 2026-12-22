"""Any channel of a file on the right axis of a chromatogram: a temperature, a flow below zero and one more UV channel, each with its unit, its value under the
pointer and at the cursor, undo, and a UV channel that moves with «Align DAD and mass». Synthetic file, no laboratory data."""
# covers: mzlab/web/gradiente.js, mzlab/web/visualizza.js, mzlab/web/canali.js
import os
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds


def channels(path):
    """Positive scans, a DAD total trace and three more channels."""
    def shape(t, at=0.0):
        return sum(a * np.exp(-0.5 * ((np.asarray(t) - c - at) / 0.05) ** 2) for c, a in [(2.0, 1.0), (4.5, 0.6), (7.0, 0.8)])
    specs = [ds._spec(i, rt, np.array([150.1, 301.2]), np.array([500.0, 1e6 * float(shape(rt, 0.12)) + 1e3])) for i, rt in enumerate(np.arange(0.2, 9.5, 0.02))]
    t = np.arange(0, 9.5, 0.01)
    uv = '<cvParam cvRef="MS" accession="MS:1000812" name="absorption chromatogram" value=""/>'
    kind = '<cvParam cvRef="MS" accession="MS:%s" name="%s chromatogram" value=""/>'
    ds._write(path, specs, [ds._chrom(0, "TWC", t, 100 * shape(t) + 1), ds._chrom(1, "UV_VIS_2", t, 50 * shape(t) + 1, uv, "absorbance unit"),
              ds._chrom(2, "Column oven", t, 40 + 0.5 * np.sin(t), kind % ("1002715", "temperature"), "degree Celsius"), ds._chrom(3, "Drift", t, 0.2 * np.sin(t), kind % ("1003020", "flow rate"), "milliliter per minute")])


def pick(pg, name):
    """opens the menu of the TIC and its submenu, then clicks a channel; the names offered"""
    pg.evaluate("(() => { const b = _tic.cv.getBoundingClientRect(); _tic.cv.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: b.x + b.width / 2, clientY: b.y + b.height / 2 })); })()")
    row = pg.locator('#ctx [data-azione="chrom.channel"]')
    if not row.count() or not row.is_visible():
        pg.locator('#ctx [data-azione="menu.more"]').hover()
    row.hover()
    rows = pg.locator('#ctx [role^="menuitem"]', has_text=name)
    rows.last.wait_for(state="visible"); rows.last.click()


r = Run(port=free_port(), wd="/tmp/wd_right_axis")
try:
    with tempfile.TemporaryDirectory() as folder, sync_playwright() as p:
        channels(Path(folder) / "channels.mzML")
        pg = r.page(p, viewport={"width": 1280, "height": 800})
        pg.set_input_files("#pick", str(Path(folder) / "channels.mzML"))
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("window._tic = E.panels.find(q => q.type === 'chrom' && q.tab === 'full')")
        wait_for_js(pg, "_tic._a?.sr?.length && E.files[0].analog.length === 3")
        edge = pg.evaluate("_tic._a.W - _tic._a.X(_tic._a.x1)")

        pick(pg, "Column oven")
        wait_for_js(pg, "_tic.overlay === 'an:Column oven' && _tic._a.press === true")
        assert pg.evaluate("_tic._a.W - _tic._a.X(_tic._a.x1)") > edge                      # room for the axis
        assert "40" in pg.evaluate("(() => { _tic.cur = 3; cursorLine(_tic); return GRADIENTE.cursorText(_tic); })()")
        assert pg.evaluate("CANALI.unit(E.files[0].analog.find(a => a.id === 'Column oven').unit)") == "°C"          # the symbol, or the axis title is cut
        print("a temperature on the right axis, its value at the cursor OK")

        pick(pg, "Drift")
        wait_for_js(pg, "_tic.overlay === 'an:Drift' && _tic._a.press === true && GRADIENTE.cursorText(_tic) !== ''")
        v = pg.evaluate("(() => { _tic.cur = 4.7; cursorLine(_tic); return GRADIENTE.cursorText(_tic); })()")
        assert "-0.2" in v or "-0.19" in v, v                                                # below zero, not cut at 0
        near = pg.evaluate("(() => { const a = _tic._a, hit = []; for (let y = M.t; y < a.H - M.b; y += 4) if (GRADIENTE.hover(_tic, 4.7, y)) hit.push(y); return [hit.length, hit.at(-1) < a.H - M.b]; })()")
        assert near[0] >= 2 and near[1], near                                                # the box is on the curve, inside the plot
        print("a channel with negative values keeps them inside the plot OK")

        pg.evaluate("HISTORY.undo()"); wait_for_js(pg, "_tic.overlay === 'an:Column oven'")
        pick(pg, "UV_VIS_2")
        wait_for_js(pg, "_tic.overlay === 'an:UV_VIS_2' && _tic._a.press === true && !!_tic.el.querySelector('[data-o=pdaAlign]')")
        pg.evaluate("_tic.pdaDelay = 0.5; _tic.pdaAlign = true; draw(_tic)"); ready(pg)
        v = pg.evaluate("(() => { _tic.cur = 2.5; cursorLine(_tic); return GRADIENTE.cursorText(_tic); })()")
        assert "51" in v or "50" in v, v                                                     # the top of the UV peak, moved by the delay
        pick(pg, "UV_VIS_2"); wait_for_js(pg, "_tic.overlay === null")
        assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth")
        print("one more UV channel moves by the delay; the same row takes it away OK")
finally:
    r.close()
r.report()
