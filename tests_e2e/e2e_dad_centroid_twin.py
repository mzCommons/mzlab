"""The site twin of the desktop test `a_wiff_attached_with_centroids_keeps_its_dad_map` (crates/mzlab-desktop/tests/dad.rs): a synthetic `.wiff` pair with a DAD
(the `uv` pair of that test, written with tools/wiff_riferimento.py) is attached on the built site with centroids off and then on (`MZLAB_WIFF_CENTROID`, the choice of «Centroid
profile scans»); the sample is read through the `Centroidato` wrapper of mzlab-core (crates/mzlab-wasm/src/natives.rs) and `api/map?kind=pda` must answer the same DAD map JSON both times.
Run from the repo root: python3 tests_e2e/e2e_dad_centroid_twin.py"""
# covers: tools/wiff_riferimento.py, mzlab/web/lr-method.js, mzlab/web/rust-worker-lab.js
import json, subprocess, sys, os, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()

D = Path(tempfile.mkdtemp(prefix="dadcen_"))
SCRIPT = r'''
import sys, math
sys.path.insert(0, sys.argv[1] + "/tools")
from pathlib import Path
import wiff_riferimento as wr
out = Path(sys.argv[2])
blocks = [("scan", [(100 + 7 * j, 50 + k + (500 if j == 5 else 0)) for j in range(12)], 1000.0 * k, 50.0 + k) for k in range(40)]
ts = [0.05 * k for k in range(40)]
rows = [[10 + 400 * math.exp(-((j - 60) / 12) ** 2) * math.exp(-((t - 1.0) / 0.2) ** 2) for j in range(201)] for t in ts]
meth = {"Experiment0/ExperimentHeader": wr.header(15, 30.0)}
w = wr.Writer(); w.sample(1, blocks, meth, dad=(ts, 200.0, 1.0, rows)); w.save(out, "uv")
'''
subprocess.run([sys.executable, "-I", "-c", SCRIPT, str(ROOT), str(D)], check=True, capture_output=True)
MAP = "fetch('api/map?k=%d&kind=pda').then(r => r.text())"
NOTES = "window.__wiffNotes = []; const t0 = I18N.t.bind(I18N); I18N.t = (k, ...a) => { if (typeof k === 'string' && k.startsWith('note.wiff.')) window.__wiffNotes.push(k); return t0(k, ...a); };"

def attach(p, port, wd, centroid):
    """One fresh browser: the pair loaded with the centroid choice; returns (map JSON text, the wiff notes the load raised)."""
    r = Run(port=port, wd=wd)
    try:
        pg = r.page(p)
        pg.evaluate(f"window.MZLAB_WIFF_CENTROID = {str(centroid).lower()};")
        pg.evaluate(NOTES)
        pg.set_input_files("#pick", [str(D / "uv.wiff"), str(D / "uv.wiff.scan")])
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=90000); pg.click("text=Load data"); ready(pg)
        wait_for_js(pg, "E.files.length >= 1", timeout=120000)
        k = pg.evaluate("E.files[0].k")
        return pg.evaluate(MAP % k), pg.evaluate("window.__wiffNotes"), [x for x in r.errs if x[0] == "pageerror"]
    finally:
        r.close()

got = {}
try:
    with sync_playwright() as p:
        for c, port in ((False, 8883), (True, 8884)):
            step(f"the pair attaches with centroids {'on' if c else 'off'} and answers a DAD map", lambda c=c, port=port: got.__setitem__(c, attach(p, port, f"/tmp/wd_dadcen_{int(c)}", c)))
        def twin():
            (off, n_off, e_off), (on, n_on, e_on) = got[False], got[True]
            assert "note.wiff.centroided" in n_on and "note.wiff.centroided" not in n_off, (n_off, n_on)      # the choice reached the attach: without it both loads would be the same one
            for t in (off, on):
                j = json.loads(t)
                assert "error" not in j and j, t[:300]
            assert on == off, "centroiding must not hide or change the DAD map"
            assert not e_off and not e_on, (e_off, e_on)
        step("the DAD map is the same JSON with centroids on and off", twin)
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s.startswith("FAIL") for _, s in steps) else 0)
