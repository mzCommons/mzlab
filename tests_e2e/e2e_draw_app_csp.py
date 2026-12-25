"""Drawing under the CSP of the desktop app: Ketcher must start with the page CSP of `tauri.conf.json` (no 'unsafe-eval') on its frame.
Up to 1.0.0 the app gave the frame that CSP, and a new web part keeps running in such an old binary, so an eval at Ketcher's start meant
"Ketcher did not start" there while the site was fine. The frame's own page gets the app's CSP header here; the editor starts and draws."""
# covers: mzlab/web/draw.js, mzlab/web/vendor/ketcher/assets, tools/ketcher_senza_monomeri.py
import json, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
CONF = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "mzlab-desktop", "tauri.conf.json")
CSP = json.load(open(CONF))["app"]["security"]["csp"]
r = Run(port=8961, wd="/tmp/wd_drawappcsp")
step = steps = Steps()
try:
    assert "'unsafe-eval'" not in CSP.split("script-src", 1)[1].split(";", 1)[0], "the app CSP allows eval: this test would prove nothing"
    with sync_playwright() as p:
        pg = r.page(p, service_workers="block"); pg.set_viewport_size({"width": 1300, "height": 900})
        errors = []
        pg.on("pageerror", lambda e: errors.append(str(e)[:200]))
        def with_csp(route):
            res = route.fetch()
            route.fulfill(response=res, headers={**res.headers, "content-security-policy": CSP})
        pg.route("**/vendor/ketcher/index.html", with_csp)
        def starts():
            pg.click("#nav [data-v=draw]")
            wait_for_js(pg, "!!(window.TPDraw && TPDraw.ready()) && !document.getElementById('kframe').classList.contains('kwait') || !document.getElementById('kfail').hidden", timeout=60000)
            assert pg.evaluate("document.getElementById('kfail').hidden"), ("Ketcher did not start under the app CSP", errors)
            assert not [e for e in errors if "EvalError" in e], errors
        step("1 the app CSP on Ketcher's frame: the editor starts", starts)
        def draws():
            assert pg.evaluate("TPDraw.load('CCO')")
            smi = pg.evaluate("TPDraw.smiles()")                  # a conversion by Indigo's worker
            assert smi in ("CCO", "OCC", "C(C)O"), smi
        step("2 and draws a molecule (Indigo's worker under the same CSP)", draws)
finally:
    r.close()
for s in steps: print(" ", s)
bad = [s for s in steps if s[1] != "ok"]
print("FAIL" if bad else "OK")
sys.exit(1 if bad else 0)
