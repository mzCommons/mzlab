"""Focus after a dialog closes: a window opened from a button of the panel bar gives the focus back to that button, never to the body; with Escape
and with the window's own close button. The floating calculator of the Draw view
gives it back to its toolbar button. Found by tools/fuzz_ui.py. Synthetic data."""
# covers: mzlab/web/azioni-esc.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("dlgfuoco")
r = Run(port=free_port(), wd="/tmp/wd_dlgfuoco")
FOCUS = "(() => { const a = document.activeElement; return a === document.body ? 'body' : (a.getAttribute('aria-label') || a.id || a.tagName) })()"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1024, "height": 768})
        load(pg, [D / "B_FullMass-t0.mzML"], 4000, 1)
        def xbtn(a):
            bar_loc(pg, ".pnl.chrom", a); return pg.locator(f"#pbar [data-a={a}]").first
        def xic_esc():
            xbtn("xic").click(); wait_for_js(pg, "document.querySelector('#xicdlg').open")
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#xicdlg').open")
            try: wait_for_js(pg, "document.activeElement === document.querySelector('#pbar [data-a=xic]')")
            except Exception: raise AssertionError(pg.evaluate("document.activeElement.outerHTML.slice(0, 160)"))
        step("XIC from the bar, Esc: the focus goes back to the bar button", xic_esc)
        def xic_cancel():
            xbtn("xic").click(); wait_for_js(pg, "document.querySelector('#xicdlg').open")
            pg.click("#xic-no"); wait_for_js(pg, "!document.querySelector('#xicdlg').open")
            try: wait_for_js(pg, "document.activeElement === document.querySelector('#pbar [data-a=xic]')")
            except Exception: raise AssertionError(pg.evaluate("document.activeElement.outerHTML.slice(0, 160)"))
        step("XIC from the bar, Cancel: the same", xic_cancel)
        def shortcuts():
            xbtn("log").focus(); pg.keyboard.press("Shift+?"); wait_for_js(pg, "document.querySelector('#scorc') && document.querySelector('#scorc').open")
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#scorc').open")
            wait_for_js(pg, f"{FOCUS} !== 'body'")
        step("the shortcuts panel opened from a bar button: Esc does not leave the focus on the body", shortcuts)
        def plain():
            pg.locator(XIC_BTN).first.focus() if pg.locator(XIC_BTN).first.is_visible() else None
            pg.evaluate("document.activeElement.blur()"); pg.evaluate("openXic(null)"); wait_for_js(pg, "document.querySelector('#xicdlg').open")
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#xicdlg').open")
        step("a window opened with nothing focused still closes with Esc", plain)
        def calc():
            pg.click("#nav [data-v=draw]")
            for how in ("Escape", "#calcx"):
                pg.click("#np-calc2"); wait_for_js(pg, "!Q('#calcdlg').hidden && document.activeElement.id === 'calcin'")
                pg.keyboard.press(how) if how == "Escape" else pg.click(how); wait_for_js(pg, "Q('#calcdlg').hidden")
                assert pg.evaluate("document.activeElement.id") == "np-calc2", (how, pg.evaluate(FOCUS))
        step("the floating calculator (Draw view), Esc and ×: the focus goes back to its toolbar button", calc)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
