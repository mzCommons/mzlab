"""Drawing: Ketcher starts when it is asked for from another page (the Draw page stays hidden), as the infusion graph and the checks do,
and when Draw is opened afterwards its bars are all there and the zoom is the fitted one (laid out at size zero, Ketcher drops most of its buttons)."""
# covers: mzlab/web/draw.js, mzlab/web/app.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
r = Run(port=8959, wd="/tmp/wd_dnascosto")
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:400]))
SHOWN = "[...document.getElementById('kframe').contentDocument.querySelectorAll('button')].filter(b => b.getBoundingClientRect().width > 0 && getComputedStyle(b).visibility !== 'hidden').length"
ZOOM = "(() => { const z = [...document.getElementById('kframe').contentDocument.querySelectorAll('[data-testid=zoom-selector]')].pop(); return z ? z.textContent.trim() : ''; })()"
def ready(pg): wait_for_js(pg, "!!(window.TPDraw && TPDraw.ready()) && !document.getElementById('kframe').classList.contains('kwait')", timeout=90000)
try:
    with sync_playwright() as p:
        pg = r.page(p, service_workers="block"); pg.set_viewport_size({"width": 1500, "height": 900})
        pg.click("#nav [data-v=draw]"); ready(pg); assert pg.evaluate("TPDraw.load('CCO')") is not None; frames(pg, 6)
        direct = {"buttons": pg.evaluate(SHOWN), "zoom": pg.evaluate(ZOOM)}
        r.b.close()
        pg = r.page(p, service_workers="block"); pg.set_viewport_size({"width": 1500, "height": 900})
        def from_data():
            assert pg.evaluate("document.getElementById('v-draw').offsetParent === null"), "the Draw page is shown at the start"
            assert pg.evaluate("TPDraw.load('CCO')") is not None
            ready(pg)
            assert pg.evaluate("document.getElementById('v-draw').offsetParent === null"), "the Draw page was opened by the call"
            assert pg.evaluate("document.getElementById('kframe').hasAttribute('loading')") is False, "the frame is still lazy"
            assert pg.evaluate("TPDraw.smiles()") in ("CCO", "OCC", "C(C)O"), pg.evaluate("TPDraw.smiles()")
        step("1 a structure is loaded from the Data page without opening Draw first", from_data)
        def then_open():
            pg.click("#nav [data-v=draw]"); frames(pg, 6)
            try: wait_for_js(pg, ZOOM + " === " + repr(direct["zoom"]), timeout=3000)
            except Exception: pass                             # the assertion below says what the zoom is
            got = {"buttons": pg.evaluate(SHOWN), "zoom": pg.evaluate(ZOOM)}
            assert got["buttons"] >= direct["buttons"] - 2, ("buttons missing after the hidden start", got, direct)
            assert got["zoom"] == direct["zoom"], ("zoom differs after the hidden start", got, direct)
            assert pg.evaluate("document.getElementById('v-draw').classList.contains('kpre')") is False, "the off-screen layout stays on"
        step("2 Draw opened after the hidden start has all its bars and the same zoom as when it is opened first", then_open)
        def letters():
            # Ketcher measures a letter as 0 while its page is hidden: a drawing made there had its letters far from their atoms
            off = "(() => { const t = [...document.getElementById('kframe').contentDocument.querySelectorAll('svg text[y]')].map(e => [e.getBBox(), +e.getAttribute('y')]).filter(q => q[0].height); return t.length ? Math.max(...t.map(q => Math.abs(q[0].y + q[0].height / 2 - q[1]) / q[0].height)) : 9; })()"
            wait_for_js(pg, off + " < 1", timeout=5000)
            pg.click("#nav [data-v=data]"); frames(pg, 6)
            pg.evaluate("document.getElementById('kframe').contentWindow.ketcher.editor.render.update(true)"); frames(pg, 6)
            pg.click("#nav [data-v=draw]"); wait_for_js(pg, off + " < 1", timeout=5000)
        step("3 a drawing laid out while Draw was hidden has its letters on the atoms when Draw is shown again", letters)
        def load_again():
            pg.evaluate("window.__p = TPDraw.load('CCCO'); 0")
            got = pg.evaluate("Promise.race([window.__p.then(() => 'loaded'), new Promise(r => setTimeout(() => r('asked about unsaved work'), 8000))])")
            assert got == "loaded", got
        step("4 a second load after the hidden start asks nothing: Ketcher moved the drawing, nobody edited it", load_again)
finally:
    r.close()
for s in steps: print(" ", s)
bad = [s for s in steps if s[1] != "ok"]
print("FAIL" if bad else "OK")
sys.exit(1 if bad else 0)
