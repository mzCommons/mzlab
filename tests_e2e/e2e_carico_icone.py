"""Loading screen: the method field is a slim row (no card box, still a drop target and a file picker); the loading overlay and the shared
progress panel show a turning ring (still with reduced motion) and the finished panel a check mark."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
HINTS = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1')}catch(_){}"
r = Run(port=8972, wd="/tmp/wd_ci")
def opened(b, motion):
    c = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion=motion)
    c.add_init_script(HINTS)
    pg = c.new_page(); pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_selector("#drop", timeout=120000)
    return c, pg
ANIM = "sel => getComputedStyle(document.querySelector(sel)).animationName"
PANEL = """async () => { const m = await import('./static/avanzamento.js'); const a = m.avanza(document.querySelector('#start'), {title: 'Job', n: 1});
    window.__panel = a; const b = document.querySelector('.avanza .cp-head > b'); return getComputedStyle(b, '::before').animationName; }"""
try:
    with sync_playwright() as p:
        r.page(p); b = r.b
        def row():
            c, pg = opened(b, "no-preference")
            assert pg.locator("#dropdam, #pickdam").count() == 0, "no method field on the start screen"
            assert pg.evaluate("getComputedStyle(document.querySelector('.method-row')).borderTopWidth") == "0px"
            t = pg.inner_text("#start"); assert "acquisition method" not in t, t
            assert pg.locator(".method-row h3").count() == 0, "no step heading in the method row"
            c.close()
        step("start screen: no method field, bare method row", row)
        def motion():
            c, pg = opened(b, "no-preference")
            pg.evaluate("loadingStato('Reading the files', 40)")
            pg.wait_for_selector("#ldmsg .ldic", state="attached", timeout=10000)
            assert pg.evaluate(ANIM, "#ldmsg .ldic") == "cpspin"
            assert pg.evaluate(PANEL) == "cpspin"
            pg.evaluate("window.__panel.set(0.5)")      # the coloured part is half of the bar on the screen, not only in aria-valuenow
            pg.wait_for_function("() => { const b = document.querySelector('.avanza .prog'), i = b.firstElementChild; return Math.abs(i.getBoundingClientRect().width / b.getBoundingClientRect().width - 0.5) < 0.02; }", timeout=10000)
            pg.evaluate("window.__panel.ok(); window.__panel.end()")
            pg.wait_for_selector(".avanza .cp-done", timeout=10000)
            assert pg.evaluate("getComputedStyle(document.querySelector('.avanza .cp-done > b'), '::before').content") == '"✓"'
            c.close()
        step("motion allowed: turning ring in the overlay and the panel, check mark when done", motion)
        def still():
            c, pg = opened(b, "reduce")
            pg.evaluate("loadingStato('Reading the files', 40)")
            pg.wait_for_selector("#ldmsg .ldic", state="attached", timeout=10000)
            assert pg.evaluate(ANIM, "#ldmsg .ldic") == "none"
            assert pg.evaluate(PANEL) == "none"
            c.close()
        step("reduced motion: the rings do not turn", still)
        def loose():
            c, pg = opened(b, "reduce")
            assert not pg.evaluate("document.querySelector('#drop .fmt-i')")
            pg.evaluate("""() => { const dt = new DataTransfer(); dt.items.add(new File([new Uint8Array(4)], "MSScan.bin")); dt.items.add(new File([new Uint8Array(4)], "MSPeak.bin"));
                document.getElementById("drop").dispatchEvent(new DragEvent("drop", { dataTransfer: dt, bubbles: true, cancelable: true })); }""")
            pg.wait_for_function("(document.getElementById('cartinfo').textContent || '').includes('.D')", timeout=10000)
            assert not pg.evaluate("document.getElementById('cartinfo').hidden")
            c.close()
        step("a .D folder dropped as loose files: no ⓘ on the drop area, a notice after the drop", loose)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
