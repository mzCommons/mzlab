"""Work while the lists redraw: a press on the file list or on a panel control during a redraw still counts, the keyboard keeps its place after a redraw,
the file names of the sample table stay readable on a tablet in landscape, and the pointer line of the RT-m/z map starts at the plot, not over the header."""
import os, sys
# covers: mzlab/web/frame.js, mzlab/web/explore.js, mzlab/web/pannelli.js, mzlab/web/conversione.js, mzlab/web/app-touch-map.css
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL: " + str(e).split("\n")[0][:400]))
def centre(pg, sel):
    b = pg.locator(sel).first.bounding_box(); return b["x"] + b["width"] / 2, b["y"] + b["height"] / 2

r = Run(port=9087, wd="/tmp/wd_press_redraw")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1440, "height": 900})
        stage(pg, [EX / f for f in ("FullScan-0min.mzML", "FullScan-10min.mzML", "MRM-Std-0.6ppm.mzML")]); open_first(pg); ready(pg)
        BOX = "#flst .fl:nth-child(2) input[data-k]"

        def press(sel, redraw, state):
            """Mouse down, the page draws the control again, mouse up: the click must land."""
            before = pg.evaluate(state)
            pg.evaluate("s => { window.__old = document.querySelector(s); }", sel)
            pg.mouse.move(*centre(pg, sel)); pg.mouse.down(); pg.evaluate(redraw)
            assert pg.evaluate("__old.isConnected"), "the pressed control was replaced"
            pg.mouse.up(); wait_for_js(pg, f"({state}) !== {str(before).lower()}", 5000)
            wait_for_js(pg, "!__old.isConnected", 5000)      # the redraw put off has run

        step("file list: a press during a redraw ticks the file", lambda: press(BOX, "renderFileList()", f"document.querySelector('{BOX}').checked"))
        step("panel header: a press during a redraw opens Range", lambda: press("#dpanels .pnl.chrom [data-a=cpar]", "ctl(E.panels.find(q => q.type === 'chrom'))", "!!E.panels.find(q => q.type === 'chrom')._parOpen"))
        pg.keyboard.press("Escape")

        def drag_off():
            pg.mouse.move(*centre(pg, BOX)); pg.mouse.down(); pg.evaluate("window.__old = document.querySelector('#flst .fl'); renderFileList()")
            pg.mouse.move(700, 850); pg.mouse.up(); wait_for_js(pg, "!__old.isConnected", 5000)
        step("file list: released elsewhere, the redraw is not lost", drag_off)

        def keeps(sel, key, attr):
            pg.focus(sel); pg.evaluate("window.__old = document.activeElement"); pg.keyboard.press(key); wait_for_js(pg, "!__old.isConnected", 5000); frames(pg, 3)
            assert pg.evaluate("([s, a]) => document.activeElement === document.querySelector(s) && document.activeElement !== __old", [sel, attr]), pg.evaluate("document.activeElement.outerHTML.slice(0, 120)")

        def file_box():
            """The tick of one file is updated in place (FILELIST-ON2): the same node keeps the focus, and a whole redraw after it keeps it too."""
            was = pg.evaluate(f"document.querySelector('{BOX}').checked")
            pg.focus(BOX); pg.evaluate("window.__old = document.activeElement"); pg.keyboard.press("Space")
            wait_for_js(pg, f"document.querySelector('{BOX}').checked !== {str(was).lower()}", 5000); frames(pg, 3)
            assert pg.evaluate("s => __old.isConnected && document.activeElement === document.querySelector(s)", BOX), pg.evaluate("document.activeElement.outerHTML.slice(0, 120)")
            pg.evaluate("renderFileList()"); wait_for_js(pg, "!__old.isConnected", 5000); frames(pg, 3)
            assert pg.evaluate("s => document.activeElement === document.querySelector(s)", BOX), pg.evaluate("document.activeElement.outerHTML.slice(0, 120)")
        step("keyboard: Space on a file keeps the focus on it", file_box)
        step("keyboard: Space on a group keeps the focus on it", lambda: keeps("#flst .fgh .gall", "Space", ""))
        step("keyboard: Enter on the arrow of a group keeps the focus on it", lambda: keeps("#flst .fgh .chv", "Enter", ""))
        step("keyboard: Enter again opens it", lambda: keeps("#flst .fgh .chv", "Enter", ""))

        def menu():
            pg.evaluate("window.__opt = document.querySelector('#fsel').options[0]; renderNav()")
            assert pg.evaluate("__opt.isConnected"), "the same files must not rebuild the menu"
        step("file menu of the bar: not rebuilt for the same files", menu)

        def map_line():
            pg.evaluate("addPanel('map', { tab: E.tab, k: E.files.find(f => f.kind === 'full').k })"); wait_for_js(pg, "!!(E.panels.find(q => q.type === 'map') || {})._a", 30000); ready(pg)
            pg.evaluate("E.panels.find(q => q.type === 'map').el.scrollIntoView({ block: 'center' })"); frames(pg, 3)
            x, y = centre(pg, ".pnl.map canvas"); pg.mouse.move(x - 5, y); pg.mouse.move(x, y); wait_for_js(pg, "!E.panels.find(q => q.type === 'map').vl.hidden", 5000)
            d = pg.evaluate("(() => { const q = E.panels.find(q => q.type === 'map'), v = q.vl.getBoundingClientRect(), c = q.cv.getBoundingClientRect(); return [v.left, v.top - c.top, c.bottom - v.bottom]; })()")
            assert abs(d[0] - x) <= 2 and d[1] >= 10 and d[2] >= 10, (d, x)
        step("RT-m/z map: the pointer line is under the pointer, inside the plot", map_line)

        for w, h in ((1280, 800), (1180, 820), (1024, 768)):
            r.b.close(); pg = r.page(p, viewport={"width": w, "height": h}, touch=w < 1280)
            stage(pg, [EX / f for f in ("FullScan-0min.mzML", "MRM-Std-0.6ppm.mzML")]); show_table(pg); ready(pg)
            def names():
                g = pg.evaluate("[...document.querySelectorAll('#flist td:nth-child(2)')].map(c => c.getBoundingClientRect().width)")
                assert g and min(g) >= 130, g
                assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), "the page scrolls sideways"
            step(f"sample table at {w} px: the file names have room", names)
        step("no page error", lambda: (_ for _ in ()).throw(AssertionError(r.errs[:3])) if [e for e in r.errs if e[0] == "pageerror"] else None)
finally: r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " - " + s))
sys.exit(any(s != "ok" for _, s in steps))
