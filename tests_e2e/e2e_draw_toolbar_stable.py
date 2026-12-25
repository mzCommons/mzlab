"""Drawing: hiding the panels column does not resize Ketcher's toolbars (at 1920 px wide Ketcher alone would grow its top bar from 40 to 64 px), and the header icons look the same in Data and in Drawing."""
# covers: mzlab/web/draw.js, mzlab/web/app.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:240]))
# size of the top bar, of one of its buttons and of the side toolbars, inside Ketcher's frame
KET = """() => { const d = document.querySelector('#kframe').contentDocument, box = q => { const e = [...d.querySelectorAll(q)].find(x => x.getClientRects().length), r = e.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height)]; };   // Ketcher keeps a second, hidden copy of its toolbars: the one with a box
  return { w: d.defaultView.innerWidth, top: box('[class*="App-module_top"]').slice(1), btn: box('[data-testid="open-file-button"]'), left: box('[class*="LeftToolbar-module_root"]'), right: box('[class*="RightToolbar-module_root"]') }; }"""
# what the header icons look like: position-free (size, colour, stroke) so that a hidden or moved button does not matter
HDR = """() => [...document.querySelectorAll('header button, header a')].filter(e => e.querySelector('svg') && e.getBoundingClientRect().width > 0).map(e => {
  const s = e.querySelector('svg'), c = getComputedStyle(s), p = s.querySelector('path,rect,circle'), r = e.getBoundingClientRect(), q = s.getBoundingClientRect();
  return [e.id, Math.round(r.width), Math.round(r.height), Math.round(q.width), c.color, p ? getComputedStyle(p).strokeWidth : ''].join('|'); })"""
r = Run(port=8992, wd="/tmp/wd_ktb")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1920, "height": 950}); wait_for_js(pg, "innerWidth === 1920"); frames(pg, 3)
        data = pg.evaluate(HDR)
        pg.click("#nav [data-v=draw]"); wait_for_js(pg, "!!window.TPDraw && TPDraw.ready()", 60000); frames(pg, 5)
        ref = {}
        def header():
            now = pg.evaluate(HDR)
            ids = [x.split("|")[0] for x in data]; common = [x for x in now if x.split("|")[0] in ids]
            assert len(common) >= 5, ("the header icons are found", now)
            assert [x for x in data if x in common] == common, ("the same icons in Data and Drawing", data, common)
        step("header icons: same size, colour and stroke in Data and in Drawing", header)
        def open_():
            ref.update(pg.evaluate(KET)); assert ref["w"] < 1920, ref
            assert ref["top"][0] <= 46 and ref["btn"][0] <= 36, ("the top bar is the normal one", ref)
        step("panels open: the frame is under 1920 px and the top bar is the normal size", open_)
        def settled():                  # the frame re-fits itself a moment after the click: read until it stops changing
            now = pg.evaluate(KET)
            for _ in range(40):
                frames(pg, 3); again = pg.evaluate(KET)
                if again == now: break
                now = again
            return now
        def closed():
            pg.click("#sb-toggle"); wait_for_js(pg, "document.getElementById('v-draw').classList.contains('noside')"); frames(pg, 5)
            now = settled(); assert now["w"] >= 1900, now                  # the editor takes the whole width: the case where Ketcher's own rules grow
            for k in ("top", "btn", "left", "right"): assert now[k] == ref[k], (k, ref[k], now[k])
        step("panels closed: top bar, buttons and side toolbars keep their size", closed)
        def back():
            pg.click("#sb-toggle"); wait_for_js(pg, "!document.getElementById('v-draw').classList.contains('noside')"); frames(pg, 5)
            now = settled()
            for k in ("top", "btn", "left", "right"): assert now[k] == ref[k], (k, ref[k], now[k])
        step("panels shown again: the same sizes", back)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
