"""Two 2D maps with marked points: each keeps its own table when both are drawn together (a redraw of the page, a reload), not only the last one (mappa-tabella.js)."""
# covers: mzlab/web/mappa-tabella.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
ROWS = "() => E.panels.filter(p => p.type === 'map').map(p => { const t = p.el.querySelector('.mztab tbody'); return t ? t.innerText.replace(/\\s+/g, ' ').trim() : null; })"
def until(pg, want, what):
    t0 = time.time(); got = pg.evaluate(ROWS)
    while got != want and time.time() - t0 < 10: hold(pg, 60); got = pg.evaluate(ROWS)
    assert got == want, f"{what}: {got}, expected {want}"
r = Run(port=9297, wd="/tmp/wd_map_two")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 2400})      # both maps in view: a panel outside it is drawn later
        pg.set_input_files("#pick", [str(EX / n) for n in ("FullScan-0min.mzML", "FullScan-30min.mzML")]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 2", 60000); ready(pg)
        pg.evaluate("setVisOf(E.files, true)"); ready(pg); pg.evaluate("E.panels.slice().forEach(q => closePanel(q)); for (const f of E.files) addPanel('map', { k: f.k }); redrawAll()"); ready(pg)
        wait_for_js(pg, "E.panels.length === 2 && E.panels.every(q => q._a && q._a.f)"); seen = []
        for i in (0, 1):
            pg.evaluate("i => { const q = E.panels[i], a = q._a; return MAPPA.addPointAt(q, (a.x0 + a.x1) / 2, (a.y0 + a.y1) / 2, 120); }", i); wait_for_js(pg, f"!!E.panels[{i}].el.querySelector('.mztab tbody tr')"); ready(pg)
        want = pg.evaluate(ROWS); assert all(want) and want[0] != want[1], want
        def redraw():
            pg.evaluate("E.panels.forEach(q => { q.el.querySelector('.mztab tbody').textContent = ''; })"); pg.evaluate("E.panels.forEach(q => draw(q))"); ready(pg); until(pg, want, "drawn together")
        step("both maps drawn again together: two tables", redraw)
        def reload():
            pg.evaluate("uiSave(true)"); ready(pg); hold(pg, 700); pg.reload(); ready(pg); wait_for_js(pg, "E.panels.filter(q => q.type === 'map' && q._a).length === 2"); until(pg, want, "after the reload")
        step("a reload gives back both tables", reload)
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
