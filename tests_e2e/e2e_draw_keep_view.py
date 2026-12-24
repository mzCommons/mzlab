"""Drawing: edits written back through the .ket (radical mark, lone pairs) keep the zoom and the position of the canvas. Ketcher's setMolecule refits the
zoom and recentres unless it gets preserveCanvasPosition (KEEP_VIEW of disegno-parziali.js): a drawing zoomed in until it fills the canvas shrank on every edit.
Needs site/static/wasm-feat/molkit (tools/build_feat_wasm.sh); SKIP without it."""
# covers: mzlab/web/disegno-radicale.js, mzlab/web/disegno-meccanismo.js, mzlab/web/disegno-parziali.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
if not os.path.exists(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site", "static", "wasm-feat", "manifest.json")):
    print("SKIP site/static/wasm-feat is missing (tools/build_feat_wasm.sh site/static)"); sys.exit(0)
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
r = Run(port=9141, wd="/tmp/wd_keep_view")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        pg.evaluate(f"{KJ}.setMolecule('CCCCCCc1ccccc1')"); wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 12", timeout=8000)
        pg.evaluate(f"{KJ}.editor.zoom(4)"); wait_for_js(pg, f"{KJ}.editor.render.options.zoom === 4", timeout=5000)   # zoomed in until the drawing fills the canvas
        VIEW = f"(()=>{{const R={KJ}.editor.render,o=R.page2obj({{clientX:0,clientY:0}});return [R.options.zoom,+o.x.toFixed(3),+o.y.toFixed(3)]}})()"
        MARKED = f"(()=>{{const a={KJ}.editor.struct().atoms.get(0);return !!(a&&a.radical)}})()"
        def same(name, run, done):
            v0 = pg.evaluate(VIEW); pg.evaluate(run); wait_for_js(pg, done, timeout=8000); v1 = pg.evaluate(VIEW)
            assert v0[0] == 4 and v1 == v0, (name, v0, v1)
        def radical():
            same("radical", f"import('/static/disegno-radicale.js').then(m=>m.toggleRadicals({KJ},[0]))", MARKED)
        step("a radical mark keeps zoom and position", radical)
        def pairs():
            same("lone pair", f"import('/static/disegno-meccanismo.js').then(m=>m.cycleLonePairs({KJ},[1]))", f"{KJ}.editor.struct().sgroups.size > 0")
        step("lone pairs keep zoom and position", pairs)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
sys.exit(1 if any(x[1] != "ok" for x in steps) else 0)
