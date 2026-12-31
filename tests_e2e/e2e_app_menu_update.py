"""Desktop app after a component update: older apps save the downloaded page without `desktop-menu.js` (#9630), so the site page loads the
copy inside the program. The menu works with such a page, the script runs once with a page that already has it, and a browser never asks for it."""
# covers: mzlab/web/nativo.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MENU = open(os.path.join(ROOT, "crates", "mzlab-desktop", "shim", "desktop-menu.js"), encoding="utf-8").read()
TAG = '<script src="static/browser.js"></script>'
FAKE = """window.MZLAB_DESKTOP = true; window.__menu = [];
  window.__TAURI__ = { event: { listen: (n, f) => { if (n === 'menu-action') window.__menu.push(f); return Promise.resolve(() => {}); } }, core: { invoke: async () => [] } };"""
step = steps = Steps()
r = Run(port=8894, wd="/tmp/wd_app_menu_update")
try:
    with sync_playwright() as p:
        pg = r.page(p, service_workers="block")          # as in the app, which has none: a worker would answer in place of the routes below
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if q.url.endswith("/desktop-menu.js") else None)
        def serve(route): route.fulfill(body=MENU, content_type="text/javascript")
        pg.route("**/static/desktop-menu.js", serve)
        def browser():
            pg.reload(); wait_for_js(pg, "document.readyState === 'complete'"); frames(pg, 3)
            assert not asked, asked
        step("a browser never asks for the app's script", browser)
        pg.add_init_script(FAKE)
        def works():
            asked.clear(); pg.reload(); wait_for_js(pg, "document.readyState === 'complete' && window.__menu.length > 0"); frames(pg, 3)
            assert pg.evaluate("() => window.__menu.length") == 1 and len(asked) == 1, asked
            for view in ("draw", "data"):
                pg.evaluate("v => window.__menu[0]({ payload: 'view.' + v })", view); wait_for_js(pg, "S.view === '%s'" % view)
        step("a page saved without the tag: the menu works", works)
        def once():
            def patched(route):
                res = route.fetch(); html = res.text(); assert TAG in html
                route.fulfill(response=res, body=html.replace(TAG, '<script src="static/desktop-menu.js"></script>\n' + TAG, 1))
            pg.route(f"http://127.0.0.1:{r.port}/", patched)
            asked.clear(); pg.reload(); wait_for_js(pg, "document.readyState === 'complete' && window.__menu.length > 0"); frames(pg, 5)
            assert pg.evaluate("() => window.__menu.length") == 1 and len(asked) == 1, (asked, pg.evaluate("() => window.__menu.length"))
        step("a page with the tag: the script runs once", once)
    assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
finally:
    r.close()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
