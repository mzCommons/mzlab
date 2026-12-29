# e2e_tinte: the Tint of the settings (Slate, Paper, Sage, Daylight, Lavender, Graphite) colours the light theme at once and after a reload (first paint included),
# is one undoable action, leaves the dark theme alone, and «Restore defaults» brings Slate back
# covers: mzlab/web/settings.js, mzlab/web/impostazioni-comp.js, mzlab/web/app.css, mzlab/web/index.html
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
BG = "getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()"
r = Run(port=8897, wd="/tmp/wd_tinte")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        wait_for_js(pg, "typeof uipOpen === 'function'")
        def default_day():
            assert pg.evaluate(BG) == "#f2f5f9" and pg.evaluate("document.documentElement.getAttribute('data-tone')") == "slate"
        step("the default is Slate", default_day)
        def pick():
            pg.evaluate("document.querySelector('#np-set').click()"); wait_for_js(pg, "!!document.querySelector('#uipset')")
            names = pg.evaluate("[...document.querySelectorAll('input[name=uip-tone]')].map(i => i.closest('label').textContent.trim())")
            assert names == ["Slate", "Paper", "Sage", "Daylight", "Lavender", "Graphite"], names
            pg.locator("input[name=uip-tone][value=paper]").check()
            wait_for_js(pg, "document.documentElement.getAttribute('data-tone') === 'paper'")
            wait_for_js(pg, f"{BG} === '#f6f0e1'")
        step("Paper colours the page at once", pick)
        def reload_keeps():
            pg.reload(); wait_for_js(pg, "typeof uipOpen === 'function'")
            assert pg.evaluate(BG) == "#f6f0e1", pg.evaluate(BG)
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.prefs')).tone") == "paper"
        step("the choice survives a reload", reload_keeps)
        def first_paint():
            # the inline script of index.html sets data-tone before any other script: seen at DOMContentLoaded
            pg.add_init_script("document.addEventListener('DOMContentLoaded', () => { window.__tone0 = document.documentElement.getAttribute('data-tone'); })")
            pg.reload(); wait_for_js(pg, "typeof uipOpen === 'function'")
            assert pg.evaluate("window.__tone0") == "paper", pg.evaluate("window.__tone0")
        step("the tint is there from the first paint", first_paint)
        def dark_alone():
            pg.evaluate("document.documentElement.setAttribute('data-theme','dark')")
            assert pg.evaluate(BG) == "#14171b", pg.evaluate(BG)
            pg.evaluate("document.documentElement.setAttribute('data-theme','light')")
        step("the dark theme keeps its own colours", dark_alone)
        def undo_and_reset():
            pg.evaluate("document.querySelector('#np-set').click()"); wait_for_js(pg, "!!document.querySelector('#uipset')")
            pg.locator("input[name=uip-tone][value=lavender]").check(); wait_for_js(pg, "document.documentElement.getAttribute('data-tone') === 'lavender'")
            pg.evaluate("document.querySelector('#np-set').click()"); pg.mouse.click(700, 500); pg.keyboard.press("Control+z"); wait_for_js(pg, "document.documentElement.getAttribute('data-tone') === 'paper'")
            pg.evaluate("uipRestore()"); wait_for_js(pg, "document.documentElement.getAttribute('data-tone') === 'slate'")
            assert pg.evaluate(BG) == "#f2f5f9"
        step("undo goes back one tint, Restore defaults to Slate", undo_and_reset)
        def migrates():       # settings saved with an older tint (no tone version) move once to Slate, then a choice is kept
            pg.evaluate("localStorage.setItem('mzlab.prefs', JSON.stringify({v: 2, theme: 'light', tone: 'day'}))"); pg.reload(); wait_for_js(pg, "typeof uipOpen === 'function'")
            assert pg.evaluate("document.documentElement.getAttribute('data-tone')") == "slate"
            pg.evaluate("uipDo(() => { UIP.tone = 'day'; }); uipSave(); uipApply()"); pg.reload(); wait_for_js(pg, "typeof uipOpen === 'function'")
            assert not pg.evaluate("document.documentElement.hasAttribute('data-tone')") and pg.evaluate("UIP.tone") == "day"
            pg.evaluate("localStorage.setItem('mzlab.prefs', JSON.stringify({v: 2, theme: 'light', tone: 'sky', tv: 2}))"); pg.reload(); wait_for_js(pg, "typeof uipOpen === 'function'")
            assert pg.evaluate("[window.__tone0, document.documentElement.getAttribute('data-tone'), UIP.tone]") == ["slate"] * 3      # Sky was removed: Slate from the first paint
        step("older saved tints move once to Slate, a new choice is kept", migrates)
        def pulita():
            bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
            assert not bad, bad
        step("no errors in the console", pulita)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
