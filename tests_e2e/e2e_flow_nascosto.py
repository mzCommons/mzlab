"""Flow is a page of the main menu without a stored preference. The explicit opt-out takes away the canvas and the idle download; the page stays."""
# covers: mzlab/web/tpmine-loader.js, mzlab/web/features.js
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_flow_nascosto.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))

TABS = "[...document.querySelectorAll('#nav button[data-v]')].map(b => b.dataset.v)"
NAV = ["data", "flow", "draw"]

def visit(pg, port, path, reqs):
    pg.goto("about:blank")  # Finish the previous document before counting requests from this navigation.
    reqs.clear(); pg.goto(f"http://127.0.0.1:{port}/{path}")
    wait_for_js(pg, "window.qqReady === true", 60000)
    pg.evaluate("new Promise(r => requestIdleCallback(() => r(1), { timeout: 4000 }))")          # the package would start at this idle moment

r = Run(port=8964, wd="/tmp/wd_flow_nascosto")
try:
    with sync_playwright() as p:
        pg = r.page(p, flow_hidden=True)
        reqs = []; pg.on("request", lambda q: reqs.append(q.url))

        def spento():
            visit(pg, r.port, "?flow=0", reqs)
            assert pg.evaluate(TABS) == NAV, pg.evaluate(TABS)
            assert pg.locator("#flow-start").is_enabled()
            assert not any("/static/mzfinder/" in url for url in reqs), [u for u in reqs if "/static/mzfinder/" in u][:3]
            assert pg.evaluate("window.MZLAB_FLOW") is False and pg.evaluate("FEATURES.flow") is False
            assert not pg.evaluate("QTOOLS.list().length"), "no tool registered: the package did not run"
            pg.click("#flow-start")
            assert pg.locator("#flow-page h1").is_visible() and pg.locator("#flow-advanced").is_hidden()
        step("?flow=0: the page without the canvas, no tools package downloaded", spento)

        def mai_dipinta():
            # the way to the canvas is made by the loader: with the opt-out it must not be painted, not even for a moment
            pg.add_init_script("""new MutationObserver(() => { const b = document.querySelector('#flow-advanced');
              if (b && window.__flowEarly === undefined) window.__flowEarly = getComputedStyle(b).display; }).observe(document, { childList: true, subtree: true })""")
            visit(pg, r.port, "?flow=0", reqs)
            assert pg.evaluate("window.__flowEarly") == "none", pg.evaluate("window.__flowEarly")
        step("off: the Advanced button is never painted", mai_dipinta)

        def indirizzo():
            visit(pg, r.port, "?flow=0#/flow", reqs)
            assert pg.evaluate("S.view") == "flow" and pg.locator("#flow-page h1").is_visible() and pg.locator("#flow-advanced").is_hidden()
            assert not any("/static/mzfinder/" in url for url in reqs), [u for u in reqs if "/static/mzfinder/" in u][:3]
        step("off: the address #/flow opens the page, still without the canvas and its download", indirizzo)

        def menu():
            visit(pg, r.port, "", reqs)
            assert pg.evaluate(TABS) == NAV, pg.evaluate(TABS)
            button = pg.get_by_role("button", name="Flow", exact=True).and_(pg.locator("#nav button"))
            assert button.is_visible() and button.locator('svg[aria-hidden="true"]').count() == 1
            button.press("Enter")
            wait_for_js(pg, "S.view === 'flow' && !document.querySelector('#v-flow').hidden", 60000)
            assert pg.locator("#flow-canvas").is_hidden()
            pg.locator("#flow-advanced").press("Enter")
            pg.wait_for_selector("#flx-root", timeout=60000)
            assert pg.evaluate("document.activeElement.id") == "flow-back" and pg.locator("#nav").is_hidden()
            pg.locator("#flow-back").press("Enter")
            assert pg.locator("#flow-page").is_visible() and pg.evaluate("document.activeElement.id") == "flow-advanced"
            pg.locator("#flow-advanced").press("Enter")
            assert pg.locator("#flx-root").count() == 1, "the canvas and its plan are kept"
        step("default: Flow opens its page, Advanced the canvas, Back returns, all from the keyboard", menu)

        def parte_della_pagina():
            visit(pg, r.port, "", reqs)
            pg.locator("input[type=file]:not([webkitdirectory])").first.set_input_files(str(ROOT / "mzlab/web/esempi/HRMS-0min.mzML"))
            loaded(pg)
            pg.click("#flow-start")
            box = pg.locator("#flow-review")
            box.wait_for(timeout=60000)          # with or without the engine: this site can have no .wasm
            box.evaluate("d => { d.dataset.same = '1'; }")
            pg.locator("#flow-page").click(position={"x": 3, "y": 3}); pg.keyboard.press("Escape")
            pg.click('#nav button[data-v="data"]'); pg.click("#flow-start")
            assert box.is_visible() and box.get_attribute("data-same") == "1", "a click outside, Escape or a visit to Data must not close it"
            assert box.locator(".cl-x, .dlgx").count() == 0
        step("the settings are a part of the page: no X, not closed by Escape, by a click outside or by going to Data", parte_della_pagina)

        def stored_off():
            pg.evaluate("localStorage.setItem('mzlab.dev.flow', '0')")
            visit(pg, r.port, "", reqs)
            assert pg.evaluate(TABS) == NAV
            pg.click("#flow-start")
            assert pg.locator("#flow-page").is_visible() and pg.locator("#flow-advanced").is_hidden()
        step("explicit stored opt-out hides only the canvas", stored_off)

        def acceso():
            visit(pg, r.port, "?flow=1", reqs)
            assert pg.evaluate(TABS) == NAV, pg.evaluate(TABS)
            wait_for_js(pg, "!!window.FEATURES && FEATURES.flow === true", 20000)
            wait_for_js(pg, "QTOOLS.list().length > 0", 60000)          # the package ran and Flow registered
        step("?flow=1: the package is back", acceso)
        r.close()

        r = Run(port=8965, wd="/tmp/wd_flow_nascosto2"); pg = r.page(p)          # legacy profile with a stored preference
        reqs = []; pg.on("request", lambda q: reqs.append(q.url))
        def memorizzato():
            visit(pg, r.port, "", reqs)
            assert pg.evaluate(TABS) == NAV, pg.evaluate(TABS)
            visit(pg, r.port, "?flow=0", reqs)
            assert pg.locator("#flow-advanced").is_hidden() and not pg.evaluate("QTOOLS.list().length")
        step("existing profile: the tab shows; ?flow=0 takes the canvas away again", memorizzato)

        def pulita():
            bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
            assert not bad, bad
        step("no errors in the console", pulita)
        r.close()
except Exception as e:
    steps.append(("setup", "FAIL " + str(e)[:400]))
    try: r.close()
    except Exception: pass
for n, v in steps: print(v.split(" ")[0].upper(), n, v if v != "ok" else "")
sys.exit(1 if any(v != "ok" for n, v in steps) else 0)
