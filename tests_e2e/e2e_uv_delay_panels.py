"""«Align DAD and mass» on every optical trace: a second UV channel and the TWC over a TIC move by the delay of the detectors like the DAD panel does, a part of
a mixed file (positive and negative scans) has the delay of its file, linked panels keep one zoom; the EIC strip of the UV map uses the ppm of a high-resolution
file. Synthetic files (tools/dati_sintetici.py helpers, tests/data/thermo_uv), no laboratory data."""
# covers: mzlab/web/visualizza.js, mzlab/web/dad-mrm.js, mzlab/web/mappa-dad-ms.js
import os
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds

LAG = 0.12          # minutes: the mass spectrometer sees a peak this much later than the UV cell
PEAKS = [(2.0, 1.0), (4.5, 0.6), (7.0, 0.8)]


def mixed(path):
    """Positive and negative scans in turn, a DAD total trace and one more UV channel."""
    def shape(t, at=0.0):
        return sum(a * np.exp(-0.5 * ((np.asarray(t) - c - at) / 0.05) ** 2) for c, a in PEAKS)
    specs, i = [], 0
    for rt in np.arange(0.2, 9.5, 0.02):
        for neg in (False, True):
            v = 1e6 * float(shape(rt, LAG)) + 1e3
            specs.append(ds._spec(i, rt + (0.01 if neg else 0), np.array([150.1, 301.2]), np.array([500.0, v]), neg=neg)); i += 1
    t = np.arange(0, 9.5, 0.01)
    ds._write(path, specs, [ds._chrom(0, "TWC", t, 100 * shape(t) + 1), ds._chrom(1, "UV_VIS_2", t, 50 * shape(t) + 1,
              '<cvParam cvRef="MS" accession="MS:1000812" name="absorption chromatogram" value=""/>', "absorbance unit")])


def top(pg, panel):
    """the time of the highest point drawn in the first series of a panel"""
    return pg.evaluate(f"(() => {{ const s = {panel}._a.sr[0]; let b = 0; for (let i = 0; i < s.y.length; i++) if (s.y[i] > s.y[b]) b = i; return s.x[b]; }})()")


r = Run(port=free_port(), wd="/tmp/wd_uv_delay_panels")
try:
    with tempfile.TemporaryDirectory() as folder, sync_playwright() as p:
        mixed(Path(folder) / "mixed.mzML")
        pg = r.page(p, viewport={"width": 1280, "height": 800})
        pg.set_input_files("#pick", str(Path(folder) / "mixed.mzML"))
        pg.click("text=Load data"); ready(pg)
        wait_for_js(pg, "E.files.length === 2 && E.files.every(f => f.pda && f.analog.some(a => a.kind === 'pda'))")
        d = pg.evaluate("Promise.all([0, 1].map(k => J('api/delay?k=' + k)))")
        assert all(abs(x["delay"]["delay"] - LAG) < 0.02 and x["delay"]["peaks"] == 3 for x in d) and d[0] == d[1], d
        print("both parts of a mixed file have the delay of the file OK")

        pg.evaluate("""async () => {
          window._tic = E.panels.find(q => q.type === 'chrom' && q.tab === 'full');
          window._uv2 = addPanel('chrom', { tab: 'full', kind: 'an:' + E.files[0].analog.find(a => a.kind === 'pda').id });
          await _uv2.ready;
        }""")
        ready(pg)
        wait_for_js(pg, "_uv2._a?.sr?.length && _tic._a?.sr?.length")
        assert abs(top(pg, "_uv2") - 2.0) < 0.02 and abs(top(pg, "_tic") - 2.0 - LAG) < 0.03
        assert pg.evaluate("TITOLI.nome(_uv2)") == "UV_VIS_2"             # its name in the file, not "AN:UV_VIS_2"
        box = "_uv2.el.querySelector('[data-o=pdaAlign]')"
        assert pg.evaluate(f"!!{box} && !!_uv2.el.querySelector('[data-o=pdadelay]') && !_tic.el.querySelector('[data-o=pdaAlign]')")
        wait_for_js(pg, f"Math.abs(+_uv2.el.querySelector('[data-o=pdadelay]').value - {LAG}) < 0.02")          # the field shows the measured delay when it arrives
        pg.evaluate(f"{box}.click()")
        wait_for_js(pg, "DISP.pdaShift(_uv2) > 0.09")
        ready(pg)
        wait_for_js(pg, f"Math.abs(_uv2._a.sr[0].x[200] - 2 - DISP.pdaShift(_uv2)) < 0.02")
        assert abs(top(pg, "_uv2") - top(pg, "_tic")) < 0.03
        pg.evaluate("(() => { const n = _uv2.el.querySelector('[data-o=pdadelay]'); n.value = '0.5'; n.dispatchEvent(new Event('change')); })()")
        wait_for_js(pg, "DISP.pdaShift(_uv2) === 0.5 && Math.abs(_uv2._a.sr[0].x[200] - 2.5) < 0.02")
        print("a second UV channel moves by the measured delay, then by the typed one OK")

        pg.evaluate("_tic.zoom = [1.5, 3]; draw(_tic); syncT(_tic)")
        wait_for_js(pg, "_uv2._a.x0 === 1.5 && _uv2._a.x1 === 3 && _tic._a.x1 === 3")
        print("one zoom for the two detectors OK")

        assert pg.evaluate("DISP.pdaShift(_tic)") == 0
        wait_for_js(pg, "!!AZIONI.get('mrm.twc')")
        shown = "AZIONI.get('mrm.pdaAlign').visible({ p: _tic })"
        assert pg.evaluate(shown) is False
        pg.evaluate("AZIONI.run('mrm.twc', { p: _tic, view: 'chrom' })")
        wait_for_js(pg, "_tic.overlay === 'twc' && _tic._a?.twc === true")
        assert pg.evaluate(shown) is True and pg.evaluate("!!_tic.el.querySelector('[data-o=pdadelay]')")
        before = top(pg, "_tic")
        assert pg.evaluate("DISP.pdaShift(_tic)") == 0.5                 # linked panels have one delay: the one typed in the UV channel
        pg.evaluate("(() => { const n = _tic.el.querySelector('[data-o=pdadelay]'); n.value = ''; n.dispatchEvent(new Event('change')); })()")
        wait_for_js(pg, f"Math.abs(DISP.pdaShift(_tic) - {LAG}) < 0.02 && DISP.pdaShift(_uv2) === DISP.pdaShift(_tic)")
        pg.evaluate("AZIONI.run('mrm.pdaAlign', { p: _tic, view: 'chrom' })")
        wait_for_js(pg, "DISP.pdaShift(_tic) === 0 && DISP.pdaShift(_uv2) === 0 && !_uv2.el.querySelector('[data-o=pdaAlign]').checked")
        wait_for_js(pg, "Math.abs(_uv2._a.sr[0].x[200] - 2) < 0.02")
        pg.evaluate("HISTORY.undo()")
        wait_for_js(pg, f"Math.abs(DISP.pdaShift(_tic) - {LAG}) < 0.02 && DISP.pdaShift(_uv2) === DISP.pdaShift(_tic)")
        pg.evaluate("_uv2.tl = false; (() => { const n = _uv2.el.querySelector('[data-o=pdadelay]'); n.value = '0.3'; n.dispatchEvent(new Event('change')); })()")
        assert pg.evaluate("DISP.pdaShift(_uv2) === 0.3 && _tic.pdaDelay == null")      # a panel out of the link keeps its own
        pg.evaluate("toggleTl(_uv2)")
        assert pg.evaluate("DISP.pdaShift(_uv2) === DISP.pdaShift(_tic)")
        print("linked panels share the delay and its undo, a panel out of the link has its own OK")
        ready(pg)
        assert top(pg, "_tic") == before                                # only the UV curve moves
        v = pg.evaluate("(() => { _tic.cur = 2 + DISP.pdaShift(_tic); cursorLine(_tic); return GRADIENTE.cursorText(_tic); })()")
        assert "101" in v or "100" in v, v                               # the top of the UV peak is read at the mass time
        assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth")
        print("the TWC over a TIC moves, the TIC stays OK")
finally:
    r.close()
r.report()
