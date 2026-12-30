# covers: mzlab/web/dialog-comune.js, mzlab/web/explore.js, mzlab/web/app.css
"""Every small dialog behaves the same: a click outside the box, the corner X and Esc cancel it; the rename field is wide and selects the name without its extension."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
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
        def long_question():
            pg.evaluate("""() => {
                window.__a = ask('Sample'.repeat(36), 'Sample A');
            }""")
            wait_for_js(pg, "document.activeElement.id === 'askin'")
            assert pg.evaluate("""() => {
                const dialog = document.querySelector('#askdlg');
                const title = dialog.querySelector('#asktxt');
                const close = dialog.querySelector('.dlgx').getBoundingClientRect();
                const text = document.createRange();
                text.selectNodeContents(title);
                return dialog.scrollWidth <= dialog.clientWidth &&
                    text.getBoundingClientRect().right <= close.left &&
                    close.bottom <= dialog.querySelector('#askin').getBoundingClientRect().top;
            }"""), "long question overflows or overlaps the close control"
            pg.keyboard.press("Shift+Tab")
            assert pg.evaluate("document.activeElement.matches('#askdlg .dlgx')")
            pg.keyboard.press("Enter")
            wait_for_js(pg, "!document.querySelector('#askdlg').open")
            assert pg.evaluate("window.__a") is None
        step("long questions wrap and the keyboard close control cancels", long_question)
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
