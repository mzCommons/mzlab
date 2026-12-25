"""Settings are remembered by themselves (APP-SETTINGS-KEPT): theme, tint and font changed in the settings, the page reloaded, no question asked, all three still set."""
# covers: mzlab/web/settings.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_settings_kept.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " ")[:600]))
r = Run(port=8871, wd="/tmp/wd_settings_kept")
ATTRS = "(() => { const h = document.documentElement; return [h.getAttribute('data-theme'), h.getAttribute('data-tone'), h.getAttribute('data-a11y-font')]; })()"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def change():
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            for name, value, attr in (("uip-th", "dark", "data-theme"), ("uip-tone", "sage", "data-tone"), ("uip-font", "atkinson", "data-a11y-font")):
                pg.evaluate("([n, v]) => document.querySelector(`input[name='${n}'][value='${v}']`).click()", [name, value])
                wait_for_js(pg, f"document.documentElement.getAttribute('{attr}') === '{value}'")
            a = pg.evaluate(ATTRS); assert a[0] == "dark" and a[2] == "atkinson", a
        step("three settings changed in the dialog", change)
        def kept():
            pg.reload(); pg.wait_for_selector("#np-set", timeout=120000)
            wait_for_js(pg, "document.documentElement.getAttribute('data-theme') === 'dark'")
            a = pg.evaluate(ATTRS)
            assert a[0] == "dark" and a[2] == "atkinson", a
            assert pg.locator("#askdlg:visible").count() == 0, "a question was asked on reload"
            prefs = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.prefs') || '{}')")
            assert prefs.get("theme") == "dark" and prefs.get("tone") == "sage", prefs
        step("after a reload the settings are still there and nothing asks", kept)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if bad else 0)
