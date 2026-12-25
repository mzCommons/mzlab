"""The table of the points and the sight make a map taller only while they are shown: a reload, a close with Undo, a hide and a show and a change of kind do not add their height again (mappa.js, explore.js panelRec)."""
# covers: mzlab/web/mappa.js, mzlab/web/explore.js, mzlab/web/panel-kind.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
MAP = "E.panels.find(p => p.type === 'map')"
def height(pg, want, what):
    t0 = time.time(); got = pg.evaluate(f"{MAP}?.h")
    while got != want and time.time() - t0 < 6: hold(pg, 60); got = pg.evaluate(f"{MAP}?.h")
    hold(pg, 200); got = pg.evaluate(f"{MAP}?.h"); assert got == want, f"{what}: {got} px, expected {want}"
def table(pg): wait_for_js(pg, f"!!{MAP}?.el.querySelector('.mztab tbody tr')"); ready(pg)
def again(pg): pg.evaluate("uiSave(true)"); ready(pg); hold(pg, 700); pg.reload(); ready(pg); wait_for_js(pg, f"!!{MAP}?._a"); ready(pg)
r = Run(port=9300, wd="/tmp/wd_map_height")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 1800})
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 1", 60000); ready(pg)
        pg.evaluate("draw(addPanel('map', { k: 0 }))"); wait_for_js(pg, f"!!{MAP}._a"); ready(pg); base = pg.evaluate(f"{MAP}.h")
        pg.evaluate(f"(() => {{ const q = {MAP}, a = q._a; return MAPPA.addPointAt(q, (a.x0 + a.x1) / 2, (a.y0 + a.y1) / 2, 120); }})()"); table(pg); tall = pg.evaluate(f"{MAP}.h"); assert tall > base, (tall, base)
        def reload():
            for i in range(2): again(pg); table(pg); height(pg, tall, f"reload {i + 1}")
        step("a map with points keeps its height after two reloads", reload)
        def undo():
            for i in range(2): pg.evaluate(f"closePanelWithUndo({MAP})"); ready(pg); pg.evaluate("HISTORY.undo()"); ready(pg); table(pg); height(pg, tall, f"close and undo {i + 1}")
        step("closed and opened again by Undo", undo)
        def hide():
            for on in (False, True): pg.evaluate("on => setVisOf(E.files, on)", on); ready(pg)
            table(pg); height(pg, tall, "hide and show")
        step("its file hidden and shown", hide)
        def kind():
            pg.evaluate(f"PANELKIND.switchTo({MAP}, 'chrom')"); ready(pg); assert pg.evaluate("E.active.type + E.active.h") == f"chrom{base}", pg.evaluate("[E.active.type, E.active.h]")
            pg.evaluate("HISTORY.undo()"); ready(pg); table(pg); height(pg, tall, "back to a map")
        step("shown as a chromatogram it has the height of the map alone", kind)
        def sight():
            pg.evaluate(f"MAPPA.delPoint({MAP}, 0)"); ready(pg); height(pg, base, "no points"); pg.evaluate(f"{MAP}.el.querySelector('[data-mz=mir]').click()"); ready(pg); hold(pg, 300)
            assert pg.evaluate(f"{MAP}.h") > base, "the sight adds its plots"; again(pg)
            height(pg, pg.evaluate(f"{base} + MAPPA.extra({MAP})"), "reload with the sight on")
        step("a reload with the sight on leaves no empty space", sight)
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
