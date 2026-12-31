"""Drawing: the cards column leaves by itself in a narrow window and comes back when it widens, unless the person hid it (or showed it in the narrow window)."""
# covers: mzlab/web/draw.js, mzlab/web/disegno-pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
NOSIDE = "document.getElementById('v-draw').classList.contains('noside')"
r = Run(port=8983, wd="/tmp/wd83")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.click("#nav button[data-v=draw]"); wait_for_js(pg, "!document.getElementById('v-draw').hidden && !!window.TPDraw && TPDraw.ready()", 60000)
        def size(w): pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 4)
        def auto():
            size(1400); assert not pg.evaluate(NOSIDE), "wide: cards shown"
            size(1000); assert pg.evaluate(NOSIDE), "narrow: cards hidden"
            size(1400); assert not pg.evaluate(NOSIDE), "wide again: cards back"
        step("narrow window hides the cards, widening brings them back", auto)
        def manual():
            pg.click("#sb-toggle"); wait_for_js(pg, NOSIDE); size(1000); size(1400)
            assert pg.evaluate(NOSIDE), "hidden by hand: stays hidden when widening"
            pg.click("#sb-toggle"); wait_for_js(pg, "!" + NOSIDE)
        step("a hand-hidden column is not brought back by the width", manual)
        def forced():
            size(1000); assert pg.evaluate(NOSIDE)
            pg.click("#sb-toggle"); wait_for_js(pg, "!" + NOSIDE); size(950); size(1000)
            assert not pg.evaluate(NOSIDE), "shown by hand in a narrow window: the width leaves it"
        step("shown by hand in a narrow window stays shown", forced)
        def reload():
            size(1000); pg.reload()
            wait_for_js(pg, "!!document.querySelector('#nav button[data-v=draw]')", 60000)
            if pg.evaluate("document.getElementById('v-draw').hidden"): pg.click("#nav button[data-v=draw]")
            wait_for_js(pg, "!document.getElementById('v-draw').hidden && !!window.TPDraw && TPDraw.ready()", 60000)
            frames(pg, 4)
        step("reload in a narrow window does not crash", reload)
        def stacked(page, touch):
            toggle = page.locator("#sb-toggle")
            activate = toggle.tap if touch else lambda: toggle.press("Enter")
            if not page.evaluate(NOSIDE): activate()
            activate()
            frames(page, 4)
            for selector in ("#sb-toggle", "#ex-smi"):
                assert page.locator(selector).evaluate("""el => {
                    const r = el.getBoundingClientRect();
                    return r.top >= 0 && r.bottom <= innerHeight && el.contains(document.elementFromPoint(
                        r.left + r.width / 2, r.top + r.height / 2));
                }"""), selector
            activate()
            frames(page, 4)
            assert page.evaluate(NOSIDE + " && scrollY === 0"), "the editor toolbar is back"
        pg.set_viewport_size({"width": 640, "height": 450})
        step("200% zoom, keyboard: the panels and toggle are in view", lambda: stacked(pg, False))
        r.b.close()
        tablet = r.page(p, touch=True, viewport={"width": 590, "height": 410}, screen={"width": 1180, "height": 820})
        tablet.tap("#nav button[data-v=draw]")
        wait_for_js(tablet, "window.TPDraw?.ready()", 60000)
        step("200% zoom, touch: the panels and toggle are in view", lambda: stacked(tablet, True))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
