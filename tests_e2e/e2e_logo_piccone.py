"""Logo easter egg (logo-piccone.js): 5 hits (click or Enter): the logo turns gold and stays gold after a reload; the next five hits
give the original logo back and leave the administrator mode (alternation, two rounds, light and dark theme); the cracks close if the hits stop; with and without reduced motion.
Run from the repo root: python3 tests_e2e/e2e_logo_piccone.py"""
# covers: mzlab/web/tpmine-loader.js, mzlab/web/logo-piccone.js, mzlab/web/help-about.js
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lib import *  # noqa: F401,F403
from playwright.sync_api import sync_playwright

R = Run(port=8863, wd="/tmp/wd_logo")
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:400]))
LOGO = "#helppop img.logo"
def info(pg):
    """the logo lives in the Info box: open it (the box closes when the page reloads)"""
    if not pg.is_visible(LOGO): wait_for_js(pg, "typeof HELP !== 'undefined'", 60000); pg.click("button.hq[data-help=header]"); pg.wait_for_selector(LOGO)
def cracks(pg): return pg.evaluate("document.querySelectorAll('#lg-fx .lg-cr.on').length")
def gold(pg): return pg.evaluate("[document.documentElement.hasAttribute('data-logo-gold'), localStorage.getItem('mzlab.logo.gold'), getComputedStyle(document.querySelector('#helppop img.logo')).filter]")
def tab(pg): return pg.evaluate("localStorage.getItem('mzlab.mzfinder') !== null")      # the logo no longer switches anything: this key must never appear
def run(p, reduced):
    tag = "reduced " if reduced else "motion "
    b = p.chromium.launch(); pg = b.new_page(viewport={"width": 800, "height": 900}, reduced_motion="reduce" if reduced else "no-preference")
    pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
    pg.on("pageerror", lambda e: R.errs.append(("pageerror", str(e))))
    pg.goto(f"http://127.0.0.1:{R.port}/"); pg.wait_for_selector("#drop", timeout=60000); pg.wait_for_timeout(1500)
    def a11y():
        info(pg)
        assert pg.get_attribute(LOGO, "tabindex") == "0" and pg.get_attribute(LOGO, "role") == "button"
        assert pg.get_attribute(LOGO, "alt") and pg.get_attribute(LOGO, "title") and gold(pg)[0] is False
    step(tag + "logo in the Info box reachable by keyboard, label kept, not gold", a11y)
    def deliberate():
        info(pg)
        pg.focus(LOGO)
        try:
            for _ in range(5): pg.keyboard.down("Space")
        finally:
            pg.keyboard.up("Space")
        assert cracks(pg) == 1 and not gold(pg)[0]
        assert pg.locator("#helppop .hp-logo #lg-fx").is_visible()
        pg.click("#helppop .x")
        assert not pg.is_visible("#lg-fx")
        info(pg)
        pg.click(LOGO)
        assert cracks(pg) == 1 and not gold(pg)[0]
        pg.click("#helppop .x")
    step(tag + "held Space counts once, closing About clears the overlay and resets progress", deliberate)
    def heal():
        info(pg)
        pg.click(LOGO); pg.click(LOGO)
        assert cracks(pg) == 2, cracks(pg)
        pg.wait_for_function("document.querySelectorAll('#lg-fx .lg-cr.on').length === 0", timeout=6000)      # the real 3 s (wait_for_timeout of lib.py is shortened)
        assert cracks(pg) == 0 and not tab(pg)
    step(tag + "2 hits = 2 stages of cracks, they close after 3 s", heal)
    def five():
        info(pg)
        for _ in range(5): pg.click(LOGO)
        pg.wait_for_function("document.documentElement.hasAttribute('data-logo-gold')", timeout=8000)
        pg.wait_for_function("getComputedStyle(document.querySelector('#helppop img.logo')).opacity === '1'", timeout=5000)
        g = gold(pg); assert g[1] == "1" and g[2] != "none", g
        assert pg.evaluate("localStorage.getItem('mzlab.admin')") == "1"      # the same gesture switches the administrator mode on
    step(tag + "5 clicks: logo gold", five)
    def reload():
        pg.reload(); pg.wait_for_selector("#drop", timeout=60000); wait_for_js(pg, "!!window.NOMI", 60000); info(pg)      # logo-piccone.js loads after the drop zone shows: the stored gold must be applied first
        g = gold(pg); assert g[0] and g[2] != "none", g
    step(tag + "gold after reload", reload)
    def bright(): return pg.evaluate("parseFloat((getComputedStyle(document.querySelector('#helppop img.logo')).filter.match(/brightness\\(([\\d.]+)\\)/)||[0,0])[1])")
    def themes():
        pg.evaluate("document.documentElement.setAttribute('data-theme','dark')"); d = bright()
        pg.evaluate("document.documentElement.setAttribute('data-theme','light')"); l = bright()
        assert d >= 2 and l < 1.5, (d, l)                                 # the gold is brighter in the dark theme (readable on the dark header)
    step(tag + "gold: brighter in the dark theme, as before in the light one", themes)
    def keyboard():
        info(pg)
        pg.evaluate("window.__noReload = 1"); pg.focus(LOGO)
        for _ in range(5): pg.keyboard.press("Enter"); pg.wait_for_timeout(80)
        pg.wait_for_function("!window.__noReload", timeout=15000)      # the same gesture leaves the administrator mode and reloads the page (which closes the Info box)
        pg.wait_for_selector("#drop", timeout=60000); wait_for_js(pg, "!!window.NOMI", 60000); info(pg)
        g = gold(pg); assert g[0] is False and g[1] is None and g[2] == "none", g
        assert pg.evaluate("localStorage.getItem('mzlab.admin')") is None
    step(tag + "second round (Enter x5): original logo back, administrator mode off", keyboard)
    def reload2():
        pg.reload(); pg.wait_for_selector("#drop", timeout=60000); wait_for_js(pg, "!!window.NOMI", 60000); info(pg)      # logo-piccone.js loads after the drop zone shows: the stored gold must be applied first
        g = gold(pg); assert g[0] is False and g[2] == "none" and not tab(pg), g
    step(tag + "original logo after a reload", reload2)
    def third():
        info(pg)
        for _ in range(5): pg.click(LOGO)
        pg.wait_for_function("document.documentElement.hasAttribute('data-logo-gold')", timeout=15000)
        for _ in range(5):
            pg.wait_for_function("getComputedStyle(document.querySelector('#helppop img.logo')).opacity === '1'", timeout=5000); pg.click(LOGO)
        pg.wait_for_function("!document.documentElement.hasAttribute('data-logo-gold')", timeout=15000)
    step(tag + "third and fourth round alternate again (gold, original)", third)
    b.close()
try:
    with sync_playwright() as p:
        run(p, True); run(p, False)
finally:
    R.close()
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
bad = [s for s in steps if s[1] != "ok"]
errs = [e for e in R.errs if e[0] == "pageerror"]
if errs: print("page errors:", errs); bad.append(("errors", "x"))
sys.exit(1 if bad else 0)
