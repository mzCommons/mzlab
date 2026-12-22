"""Flow is available from the main menu without a stored preference. The explicit opt-out disables the canvas route and idle download. Guided Flow remains available."""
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
            assert pg.evaluate(TABS) == ["data", "draw"], pg.evaluate(TABS)
            assert pg.locator("#flow-start").is_visible() and pg.locator("#flow-start").is_disabled()
            assert not any("/static/mzfinder/" in url for url in reqs), [u for u in reqs if "/static/mzfinder/" in u][:3]
            assert pg.evaluate("window.MZLAB_FLOW") is False and pg.evaluate("FEATURES.flow") is False
            assert not pg.evaluate("QTOOLS.list().length") and not pg.evaluate("!!document.querySelector('#v-flow')"), "no tool registered: the package did not run"
        step("?flow=0: no Flow tab, no tools package downloaded", spento)

        def mai_dipinta():
            # the tab is in index.html and removed by the loader, which runs late: until then it must not be painted (it showed for a moment on a reload)
            pg.add_init_script("document.addEventListener('DOMContentLoaded', () => { const b = document.querySelector('#nav [data-v=flow]'); window.__flowEarly = b ? getComputedStyle(b).display : 'none'; })")
            visit(pg, r.port, "?flow=0", reqs)
            assert pg.evaluate("window.__flowEarly") == "none", pg.evaluate("window.__flowEarly")
        step("off: the Flow tab is never painted, not even before the loader runs", mai_dipinta)

        def indirizzo():
            visit(pg, r.port, "?flow=0#/flow", reqs)
            assert pg.evaluate("S.view") == "data" and pg.evaluate("!document.querySelector('#v-flow')")
        step("off: the address #/flow stays on Data", indirizzo)

        def menu():
            visit(pg, r.port, "", reqs)
            assert pg.evaluate(TABS) == ["data", "draw", "flow"], pg.evaluate(TABS)
            assert pg.locator('#nav [data-v="draw"] + #flow-start').is_visible()
            assert pg.locator("#flow-start svg").count() == 1
            button = pg.get_by_role("button", name="Canvas", exact=True).and_(pg.locator("#nav button"))
            assert button.is_visible() and button.locator('svg[aria-hidden="true"]').count() == 1
            button.press("Enter")
            wait_for_js(pg, "S.view === 'flow' && !document.querySelector('#v-flow').hidden", 60000)
        step("default: the Canvas tab opens the editor from the keyboard", menu)

        def stored_off():
            pg.evaluate("localStorage.setItem('mzlab.dev.flow', '0')")
            visit(pg, r.port, "", reqs)
            assert pg.evaluate(TABS) == ["data", "draw"]
            assert pg.locator("#flow-start").is_visible()
        step("explicit stored opt-out hides only the canvas", stored_off)

        def acceso():
            visit(pg, r.port, "?flow=1", reqs)
            assert pg.evaluate(TABS) == ["data", "draw", "flow"], pg.evaluate(TABS)
            wait_for_js(pg, "!!window.FEATURES && FEATURES.flow === true", 20000)
            wait_for_js(pg, "QTOOLS.list().length > 0", 60000)          # the package ran and Flow registered
        step("?flow=1: the tab and the package are back", acceso)
        r.close()

        r = Run(port=8965, wd="/tmp/wd_flow_nascosto2"); pg = r.page(p)          # legacy profile with a stored preference
        reqs = []; pg.on("request", lambda q: reqs.append(q.url))
        def memorizzato():
            visit(pg, r.port, "", reqs)
            assert pg.evaluate(TABS) == ["data", "draw", "flow"], pg.evaluate(TABS)
            visit(pg, r.port, "?flow=0", reqs)
            assert pg.evaluate(TABS) == ["data", "draw"] and not pg.evaluate("QTOOLS.list().length")
        step("existing profile: the tab shows; ?flow=0 turns it off again", memorizzato)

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
