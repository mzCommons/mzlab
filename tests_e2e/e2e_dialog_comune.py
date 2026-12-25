# covers: mzlab/web/dialog-comune.js, mzlab/web/explore.js, mzlab/web/app.css
"""Every small dialog behaves the same: a click outside the box, the corner X and Esc cancel it; the rename field is wide and selects the name without its extension."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:240]))
r = Run(port=8793, wd="/tmp/wd_dialog_comune")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t15")]); ready(pg)
        pg.click("text=Load data"); ready(pg)
        def open_ask(): pg.evaluate("(() => { window.__a = ask('Sample name', 'a-long-sample-name-for-this-test.mzML'); })()"); wait_for_js(pg, "document.querySelector('#askdlg').open")
        def wide():
            open_ask()
            w = pg.evaluate("document.querySelector('#askin').getBoundingClientRect().width")
            assert w >= 440, ("field too narrow", w)
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#askdlg').open")
        step("rename field is at least 440 px wide", wide)
        def outside():
            open_ask(); pg.mouse.click(5, 5); wait_for_js(pg, "!document.querySelector('#askdlg').open")
        step("click outside cancels the question", outside)
        def corner():
            open_ask(); assert pg.evaluate("!!document.querySelector('#askdlg .dlgx')"), "no corner X"
            pg.click("#askdlg .dlgx"); wait_for_js(pg, "!document.querySelector('#askdlg').open")
        step("corner X cancels the question", corner)
        def inside():
            open_ask(); pg.click("#asktxt"); assert pg.evaluate("document.querySelector('#askdlg').open"), "closed by a click inside"
            pg.keyboard.press("Escape")
        step("a click inside keeps it open", inside)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
