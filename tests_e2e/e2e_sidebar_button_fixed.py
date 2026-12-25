"""The panel button of the header (left of the Data | Drawing tabs) never moves: open or closed column, Data or Drawing, and on macOS it stays clear of the traffic lights."""
# covers: mzlab/web/barra.js, mzlab/web/draw.js, mzlab/web/app.css, crates/mzlab-desktop/shim/desktop-titlebar.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:240]))
BOX = "(()=>{const r=document.getElementById('sb-toggle').getBoundingClientRect();return [Math.round(r.left),Math.round(r.top),Math.round(r.width),Math.round(r.height)]})()"
r = Run(port=8982, wd="/tmp/wd82")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        ref = {}
        def data():
            assert pg.is_visible("#sb-toggle"), "visible in Data"
            ref["box"] = pg.evaluate(BOX); assert ref["box"][0] < 40, ref["box"]          # first thing at the left of the header
            assert pg.get_attribute("#sb-toggle", "aria-pressed") == "true"
            pg.click("#sb-toggle"); wait_for_js(pg, "document.getElementById('sb-toggle').getAttribute('aria-pressed') === 'false'"); frames(pg, 3)
            assert pg.evaluate(BOX) == ref["box"], pg.evaluate(BOX)
            pg.click("#sb-toggle"); wait_for_js(pg, "document.getElementById('sb-toggle').getAttribute('aria-pressed') === 'true'"); frames(pg, 3)
            assert pg.evaluate(BOX) == ref["box"]
        step("Data: the button stays at the same place with the column open and closed", data)
        def tabs_after():
            nav = pg.evaluate("document.getElementById('nav').getBoundingClientRect().left")
            assert nav > ref["box"][0] + ref["box"][2], "the tabs sit to the right of the button"
        step("the Data | Drawing tabs are right of the button", tabs_after)
        def name():
            assert pg.evaluate("document.querySelector('header .logo, header .wm')") is None, "the header has neither logo nor name"
            pg.mouse.move(700, 500); frames(pg, 3)
            assert pg.evaluate("getComputedStyle(document.getElementById('sb-toggle')).backgroundColor") == "rgba(0, 0, 0, 0)", "a plain icon, no box"
        step("site: no logo or name beside the plain panel icon", name)
        def draw():
            pg.click("#nav button[data-v=draw]"); wait_for_js(pg, "!document.getElementById('v-draw').hidden && !!window.TPDraw && TPDraw.ready()", 60000); frames(pg, 3)
            assert pg.is_visible("#sb-toggle") and pg.evaluate(BOX) == ref["box"], "same place in Drawing"
            assert pg.evaluate("(()=>{const a=document.querySelector('#v-draw aside').getBoundingClientRect(),k=document.getElementById('kframe').getBoundingClientRect();return a.right<=k.left+1})()"), "panels column at the left of the editor"
            pg.click("#sb-toggle"); wait_for_js(pg, "document.getElementById('v-draw').classList.contains('noside')"); frames(pg, 3)
            assert pg.evaluate(BOX) == ref["box"]
            assert pg.get_attribute("#sb-toggle", "aria-pressed") == "false"
            pg.click("#sb-toggle"); wait_for_js(pg, "!document.getElementById('v-draw').classList.contains('noside')"); frames(pg, 3)
            assert not pg.evaluate("document.getElementById('v-draw').classList.contains('noside')") and pg.evaluate(BOX) == ref["box"]
        step("Drawing: the same button shows and hides the panels column from the same place", draw)
        def mac():
            css = (ROOT / "crates/mzlab-desktop/shim/desktop-titlebar.css").read_text()
            pg.evaluate("document.documentElement.classList.add('desk-mac')"); pg.add_style_tag(content=css); frames(pg, 3)
            b0 = pg.evaluate(BOX); assert b0[0] >= 78, "clear of the traffic lights: " + str(b0)
            assert pg.evaluate("document.querySelector('header .logo, header .wm')") is None, "the app has no logo in its title bar (like the Claude app)"
            pg.click("#nav button[data-v=data]"); wait_for_js(pg, "document.getElementById('v-draw').hidden"); frames(pg, 3)
            assert pg.evaluate(BOX)[0] == b0[0]
            pg.click("#sb-toggle"); wait_for_js(pg, "document.getElementById('sb-toggle').getAttribute('aria-pressed') === 'false'"); frames(pg, 3)
            assert pg.evaluate(BOX)[0] == b0[0] and pg.evaluate(BOX)[1] == b0[1]
        step("macOS: no logo, the button stays clear of the traffic lights and does not move when the column closes", mac)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
