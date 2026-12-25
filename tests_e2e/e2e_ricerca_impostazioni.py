"""Search box, settings: a setting is found by its name or a keyword; `dark` + Enter sets the dark theme (the undoable action of the panel); `tolerance` opens
the settings panel on the tolerance field; a toggle says what it will do."""
# covers: mzlab/web/ricerca-impostazioni.js, mzlab/web/ricerca.js, mzlab/web/settings.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8920, wd="/tmp/wd_ricerca_impostazioni")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        pg.set_input_files("#pick", [str(EX / "HRMS-0min.mzML")])
        pg.click("#opbtn"); ready(pg)
        def opn():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
        rows = lambda: pg.inner_text("#pal-l")
        def typ(q, want):
            pg.fill("#pal-in", q); wait_for_js(pg, f"document.querySelector('#pal-l').innerText.includes({want!r})")
        def dark():
            opn(); typ("dark", "Theme: Dark")
            pg.locator("#pal-l li[role=option]", has_text="Theme: Dark").first.click()
            wait_for_js(pg, "document.documentElement.getAttribute('data-theme') === 'dark'")
        step("«dark»: a row «Theme: Dark», a click sets the dark theme", dark)
        def tolerance():
            opn(); typ("tolerance", "open Settings")
            pg.locator("#pal-l li[role=option]", has_text="open Settings").first.click()
            wait_for_js(pg, "document.activeElement && document.activeElement.id === 'uip-ppm'")
        step("«tolerance»: the settings panel opens on the tolerance field", tolerance)
        def toggle():
            pg.keyboard.press("Escape"); opn(); typ("contrast", "High contrast: turn on")
        step("«contrast»: the row says what it will do", toggle)
        step("no engine miss", lambda: (lambda m: m == [] or (_ for _ in ()).throw(AssertionError(m)))(pg.evaluate("window.MZLAB_LR_MISS || []")))
finally:
    r.close()
for s in steps: print("  ", s)
print("--- BROWSER ERRORS", len(r.errs))
for e in r.errs: print(e)
bad = [e for e in r.errs if "escape its sandboxing" not in str(e)]
sys.exit(1 if any(s[1] != "ok" for s in steps) or bad else 0)
