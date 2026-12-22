"""Drawing: the cards column slides away and back like the side panel of Data (transizioni.js). The structure and the toolbars go in one
direction from the old place to the final one with no jump, the zoom the person chose stays, nothing is wider than the page, a second click in the
middle of a slide ends on the right layout, and with reduced motion nothing moves."""
# covers: mzlab/web/disegno-pannelli.js, mzlab/web/transizioni.js, mzlab/web/draw.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
# where things are in the page: middle of the structure, left and right toolbars, cards column, how much the page or the editor overflow
SEE = """window.__see = () => { const f = document.querySelector('#kframe'), d = f.contentDocument, w = d.defaultView, o = f.getBoundingClientRect().left, r = w.ketcher.editor.render;
  const bar = s => { const e = [...d.querySelectorAll(s)].find(x => x.getClientRects().length); return o + e.getBoundingClientRect().left; };
  const m = r.paper.canvas.getScreenCTM(), b = w.ketcher.editor.struct().getCoordBoundingBox(), a = document.querySelector('#v-draw aside'), c = a.getBoundingClientRect();
  return { mol: o + m.e + m.a * (b.min.x + b.max.x) / 2 * r.options.microModeScale, left: bar('[class*="LeftToolbar-module_root"]'), right: bar('[class*="RightToolbar-module_root"]'),
    aside: c.width ? c.left : null, op: +getComputedStyle(a).opacity, zoom: w.ketcher.editor.zoom(), wide: document.documentElement.scrollWidth - innerWidth, wideK: d.documentElement.scrollWidth - w.innerWidth }; };
  window.__anims = () => [...document.getAnimations(), ...document.querySelector('#kframe').contentDocument.getAnimations()].filter(a => a.effect.getKeyframes().some(k => k.transform && k.transform !== 'none'));"""
# the slide seen at fixed times: the animations are held, so a slow machine sees the same frames
HOLD = """times => { document.querySelector('#sb-toggle').click(); const all = __anims(), out = []; all.forEach(a => a.pause());
  for (const t of times) { all.forEach(a => { a.currentTime = t; }); out.push(__see()); } all.forEach(a => a.finish()); return { n: all.length, seen: out }; }"""
HID = "document.getElementById('v-draw').classList.contains('noside')"
def rest(pg):                         # nothing moves any more, neither the page nor the late work of the editor
    last = None
    for _ in range(40):
        frames(pg, 3); now = pg.evaluate("__see()")
        if now == last and not pg.evaluate("__anims().length || !!document.querySelector('#v-draw aside.sb-leaving')"): return now
        last = now
    raise AssertionError(("never at rest", last))
def one_way(name, xs, a, b):
    assert abs(xs[0] - a) <= 2, (name, "starts where it was", a, xs)
    assert abs(xs[-1] - b) <= 2, (name, "ends at the final place", b, xs)
    d = 1 if b >= a else -1
    assert all((y - x) * d >= -1 for x, y in zip(xs, xs[1:])), (name, "goes one way", xs)
def slide(pg):
    was = pg.evaluate("__see()"); hid = pg.evaluate(HID)
    s = pg.evaluate(HOLD, [0, 30, 60, 90, 120, 150, 179.9]); end = rest(pg)
    assert pg.evaluate(HID) != hid and s["n"] >= 3, s
    for k in ("mol", "left", "right"): one_way(k, [x[k] for x in s["seen"]], was[k], end[k])
    ops = [x["op"] for x in s["seen"]]
    assert all(x["aside"] is not None for x in s["seen"]), "the cards stay on screen for the whole slide"
    assert ops == sorted(ops, reverse=not hid) and 0 < ops[1] < 1, ops
    assert all(x["wide"] <= 0 and x["wideK"] <= 0 for x in [*s["seen"], end]), s
    assert (end["aside"] is None) != hid and end["op"] == 1, end
    return was, end
def start(pg, w, h):
    pg.set_viewport_size({"width": w, "height": h}); pg.click("#nav [data-v=draw]"); wait_for_js(pg, "!!window.TPDraw && TPDraw.ready()", 60000)
    pg.evaluate(SEE); pg.evaluate("TPDraw.load('CCOc1ccccc1')"); wait_for_js(pg, "document.querySelector('#kframe').contentWindow.ketcher.editor.struct().atoms.size === 9")
    if pg.evaluate(HID): pg.click("#sb-toggle")
    return rest(pg)
def there_and_back(pg):
    a, b = slide(pg)
    assert abs(b["mol"] - a["mol"]) > 100 and abs((b["left"] - a["left"]) - 2 * (b["mol"] - a["mol"])) <= 4, ("the structure keeps the middle of the canvas", a, b)
    _, c = slide(pg)
    assert all(abs(c[k] - a[k]) <= 2 for k in ("mol", "left", "right", "aside")), ("back where it was", a, c)
def zoomed(pg):
    pg.evaluate("document.querySelector('#kframe').contentWindow.ketcher.editor.zoom(2)"); a = rest(pg)
    _, b = slide(pg); _, c = slide(pg)
    assert a["zoom"] == b["zoom"] == c["zoom"] == 2 and abs(c["mol"] - a["mol"]) <= 2, (a, b, c)
def twice(pg):
    a = pg.evaluate("__see()")
    pg.evaluate("""async () => { const b = document.querySelector('#sb-toggle'); b.click(); await new Promise(r => setTimeout(r, 50)); b.click(); await new Promise(r => setTimeout(r, 50)); b.click(); await new Promise(r => setTimeout(r, 50)); b.click(); }""")
    b = rest(pg)
    assert not pg.evaluate(HID) and all(abs(b[k] - a[k]) <= 2 for k in ("mol", "left", "aside")), (a, b)
def reduced(pg):
    pg.emulate_media(reduced_motion="reduce"); frames(pg, 3)
    n = pg.evaluate("() => { document.querySelector('#sb-toggle').click(); return __anims().length; }"); a = pg.evaluate("__see()")
    assert n == 0 and a["aside"] is None, (n, a)
    b = rest(pg); assert abs(a["mol"] - b["mol"]) <= 2 and abs(a["left"] - b["left"]) <= 2, ("final at once", a, b)
try:
    with sync_playwright() as p:
        r = Run(port=8994, wd="/tmp/wd_side_slide")
        pg = r.page(p); pg.emulate_media(reduced_motion="no-preference"); start(pg, 1440, 900)
        step("1440 px: the structure and the bars slide to the final place, no jump", lambda: there_and_back(pg))
        step("the zoom the person chose stays", lambda: zoomed(pg))
        step("four quick clicks: the layout is whole", lambda: twice(pg))
        step("reduced motion: final at once", lambda: reduced(pg))
        pg.emulate_media(reduced_motion="no-preference")
        def tablet():
            pg.set_viewport_size({"width": 1180, "height": 820}); start(pg, 1180, 820); there_and_back(pg)
        step("1180 px, tablet in landscape: same", tablet)
        r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
