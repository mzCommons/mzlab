"""The separate channels of the detectors of a run (one UV wavelength, a charged aerosol detector) are signals: they are integrated with an area in their own unit,
from the base of the peak, exported whole with their name and unit, and listed under UV/Vis; the pump pressure is a reading: in bar, and it has no area. Synthetic mzML, no laboratory data."""
# covers: mzlab/web/canali.js, mzlab/web/picchi.js, mzlab/web/integrazioni-tracce.js, mzlab/web/tdati-pannelli.js, mzlab/web/explore.js
import os
import re
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds

N = 9000          # more points than the reduced trace a chart is drawn with
SIGMA, FLOOR, TOP = 0.05, 3.0, {"UV_VIS_2": 40.0, "CAD_1": 12.0}
P = "E.panels.find(q => q.type === 'chrom')"


def run_file(path):
    """MS scans, the total of a diode array, one UV channel, one CAD channel and a pump pressure in pascal; one peak at 4 min."""
    t = np.linspace(0, 9, N)
    peak = np.exp(-0.5 * ((t - 4) / SIGMA) ** 2)
    specs = [ds._spec(i, rt, np.array([150.1, 301.2]), np.array([500.0, 1000.0 + i])) for i, rt in enumerate(np.arange(0.2, 9, 0.05))]
    uv = '<cvParam cvRef="MS" accession="MS:1000812" name="absorption chromatogram" value=""/>'
    plain = '<cvParam cvRef="MS" accession="MS:1000626" name="chromatogram type" value=""/>'
    cad = re.sub(r'<cvParam [^>]*accession="MS:1003019"[^>]*/>', plain, ds._chrom(2, "CAD_1", t, TOP["CAD_1"] * peak + FLOOR, "", "pA"))      # no term names a CAD trace
    ds._write(path, specs, [ds._chrom(0, "TWC", t, 100 * peak + 1), ds._chrom(1, "UV_VIS_2", t, TOP["UV_VIS_2"] * peak + FLOOR, uv, "milliabsorbance unit"),
                            cad, ds._pressure_chrom(3)])


def show(pg, kind):
    pick_kind(pg, kind)
    wait_for_js(pg, f"{P}.kind === '{kind}' && !!{P}._a?.sr?.length && {P}._a.sr[0].key.startsWith('a|')")
    ready(pg)


r = Run(port=free_port(), wd="/tmp/wd_detector_channels")
try:
    with tempfile.TemporaryDirectory() as folder, sync_playwright() as p:
        run_file(Path(folder) / "detectors.mzML")
        pg = r.page(p, viewport={"width": 1280, "height": 800})
        pg.set_input_files("#pick", str(Path(folder) / "detectors.mzML"))
        pg.click("text=Load data"); ready(pg)
        wait_for_js(pg, "E.files.length === 1 && E.files[0].analog.length === 3")

        pg.evaluate(f"{P}.el.querySelector('[data-o=kind]').click()")
        wait_for_js(pg, f"!!{P}.el.querySelector('.can-pop:not([hidden]) [data-kind=\"an:UV_VIS_2\"]')")
        order = pg.evaluate(f"[...{P}.el.querySelectorAll('.can-pop .can-gh, .can-pop [data-kind]')].map(e => e.dataset.kind || e.textContent.trim())")
        det = next(i for i, x in enumerate(order) if x.startswith(pg.evaluate("I18N.t('canali.grp.det')")))
        assert order.index("pda") < order.index("an:UV_VIS_2") < det < order.index("an:CAD_1"), order
        assert "bar" in pg.inner_text(".can-pop:not([hidden]) [data-kind=press]") and "pascal" not in pg.inner_text(".can-pop:not([hidden])")
        pg.keyboard.press("Escape")
        print("UV channels under UV/Vis, the pressure in bar OK")

        for kind, unit in (("UV_VIS_2", "mAU"), ("CAD_1", "pA")):
            show(pg, "an:" + kind)
            sheet = pg.evaluate(f"(() => {{ const s = plotSheets({P})[0]; return [s.head, s.rows.length]; }})()")
            assert sheet[1] == N and f"{kind} ({unit})" in sheet[0][1], sheet
            head = pg.evaluate(f"TDATI_P.data({P}).head")
            assert head[2] == f"{kind} ({unit})", head
            assert pg.evaluate(f"ETPK.on({P}, 1)") is True
            assert pg.evaluate(f"guardInt({P})") is True
            pg.evaluate(f"(() => {{ const p = {P}; p.ints = []; addInt(p, p._a.sr[0], 3.7, 4.3); }})()")
            wait_for_js(pg, f"{P}.ints.length === 1 && Number.isFinite({P}.ints[0].area)")
            true = TOP[kind] * SIGMA * 60 * (2 * np.pi) ** 0.5
            area = pg.evaluate(f"{P}.ints[0].area")
            assert abs(area / true - 1) < 0.01, (area, true)
            wait_for_js(pg, f"MANTR.count() === 1 && MANTR.csv().includes('{unit}·s')")
            wait_for_js(pg, f"[...document.querySelectorAll('#manint-x th')].some(x => x.textContent.includes('{unit} × s'))")
            print(kind, "whole export, area in", unit, "x s OK")

        show(pg, "press")
        assert pg.evaluate(f"guardInt({P})") is False and pg.inner_text("#asktxt") == pg.evaluate("I18N.t('int.guard.device')")
        pg.click("#askok")
        assert pg.evaluate(f"plotSheets({P})[0].head[1]").startswith("Pressure (bar)")
        print("a pressure has no area OK")
        assert not [e for e in r.errs if e[0] in ("pageerror", "console.error")], r.errs
finally:
    r.close()
r.report()
