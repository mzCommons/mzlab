"""Text size and keyboard focus on the work area. (1) The drop area of the landing follows the text-size setting like the rest of the page
(it used to stay at a fixed 15.7 px). (2) Closing a panel with the keyboard (or all panels) never drops the focus on the page body: it goes to
a visible control. Run from the repo root: python3 tests_e2e/e2e_testo_foco.py"""
# covers: mzlab/web/app.css, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
EX = str(ROOT / "mzlab" / "web" / "esempi" / "FullScan-0min.mzML")
r = Run(port=8899, wd="/tmp/wd_testo_foco")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1280, "height": 800})
        wait_for_js(pg, "window.qqReady === true", 60000)
        def size_of(s):
            pg.evaluate("s => a11yApply({ size: s })", s)
            return pg.evaluate("() => { const f = e => parseFloat(getComputedStyle(e).fontSize); return [f(document.querySelector('#drop')), f(document.body)] }")
        def drop_scales():
            d0, b0 = size_of("")
            d1, b1 = size_of("xl")
            assert d1 / d0 > 1.2, f"drop text {d0}px -> {d1}px with the largest text size (body {b0} -> {b1})"
            assert 1.0 <= d1 / b1 <= 1.25, f"drop text {d1}px against body {b1}px"
        step("the drop area text grows with the text-size setting", drop_scales)
        def focus_kept():
            pg.evaluate("s => a11yApply({ size: s })", "")
            pg.set_input_files("#pick", EX); open_first(pg); ready(pg)
            pg.evaluate("() => document.querySelector('#np-closeall').focus()")
            pg.keyboard.press("Enter"); wait_for_js(pg, "() => document.querySelectorAll('#dpanels .pnl').length === 0", 10000)
            tag = pg.evaluate("() => document.activeElement === document.body ? 'BODY' : (document.activeElement.id || document.activeElement.tagName)")
            assert tag != "BODY", "the focus fell on the page body after closing every panel"
        step("closing the panels from the keyboard leaves the focus on a control", focus_kept)
        pg.close()
finally:
    r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n, "" if s == "ok" else s)
errs = [e for e in r.errs if e[0] in ("pageerror",)]
if errs: print("PAGE ERRORS", errs[:3])
sys.exit(1 if any(s != "ok" for _, s in steps) or errs else 0)
