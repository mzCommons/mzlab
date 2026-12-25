"""Data side panel closing and opening with motion on: the toolbar (#tools) and the panel bar (#pbar) slide together with the cards on every
frame (they used to jump to their final place at once, over the fading panel; a re-arrangement of the cards right after the refit cancelled their slide too),
and the page never gets wider than the window while they slide."""
# covers: mzlab/web/transizioni.js, mzlab/web/transizioni.css
import sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import numpy as np, dati_sintetici as ds
tmp = Path(tempfile.mkdtemp(prefix="scivola_"))
FILES = []
for i in range(2):
    p = tmp / f"S_{i:02d}.mzML"; ds.ms2(p, np.random.default_rng(i), 15); FILES.append(str(p))
# every frame for 1.2 s: x of the toolbar, of the panel bar and of the first card, and the page width
TRACK = """() => new Promise(done => { const out = [], t0 = performance.now(), x = q => { const e = document.querySelector(q); return e ? Math.round(e.getBoundingClientRect().x) : null; };
  const f = () => { out.push([x('#tools'), x('#pbar'), x('#dpanels>.pnl'), document.documentElement.scrollWidth - innerWidth]); if (performance.now() - t0 < 1200) requestAnimationFrame(f); else done(out); };
  requestAnimationFrame(f); })"""
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL: " + " | ".join(str(e).split("\n")[:4])[:1500]))
r = Run(port=8894, wd="/tmp/wd_scivola")
try:
    with sync_playwright() as p:
        pg = r.page(p, motion=True)
        pg.set_viewport_size({"width": 1300, "height": 820})
        pg.goto(f"http://127.0.0.1:{r.port}/")
        pg.wait_for_selector("#drop"); wait_for_js(pg, "window.qqReady === true", 60000)
        pg.set_input_files("#pick", FILES); open_first(pg); ready(pg)
        def slide(label):
            pg.evaluate("window.__tr = null"); pg.evaluate(f"(() => {{ const t = {TRACK}; t().then(o => {{ window.__tr = o; }}); }})()")
            pg.click("#sb-toggle"); wait_for_js(pg, "window.__tr !== null", 10000)
            tr = pg.evaluate("window.__tr")
            xs = [f[2] for f in tr]
            assert len(set(xs)) > 2, f"{label}: the cards slide over several frames: {sorted(set(xs))}"
            bad = [f for f in tr if f[2] is not None and (abs(f[0] - f[2]) > 1 or abs(f[1] - f[2]) > 1)]
            assert not bad, f"{label}: toolbar and panel bar move with the cards (tools, pbar, card): {bad[:5]}"
            wide = [f[3] for f in tr if f[3] > 0]
            assert not wide, f"{label}: the page got wider than the window while sliding: {wide[:5]}"
        step("closing the side panel: bars and cards slide together, no horizontal overflow", lambda: slide("close"))
        ready(pg)
        step("opening it again: the same", lambda: slide("open"))
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
