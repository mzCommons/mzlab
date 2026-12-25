# e2e_dialog_dirty: a dialog marked data-track asks «Close and lose your unsaved changes?» only when something was typed and not yet kept: Esc, a click outside
# and its X wait for the answer (No keeps it open), Add clears the mark, a reopened dialog starts clean, and a dialog without data-track never asks
# covers: mzlab/web/dialog-comune.js, mzlab/web/columns-samples.js, mzlab/web/fair.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
OPEN = "(() => { const d = document.getElementById('colsdlg'); return !!d && d.open; })()"
ASK = "(() => { const d = document.getElementById('askdlg'); return !!d && d.open; })()"
r = Run(port=8874, wd="/tmp/wd_dialog_dirty")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "!!document.querySelector('#pick')", 30000)
        pg.set_viewport_size({"width": 1400, "height": 900})
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t10")])
        frames(pg, 3); pg.click("text=Load data"); ready(pg)
        pg.click("#samptab"); wait_for_js(pg, "!!document.querySelector('#colsbtn')", 30000)
        def opened():
            pg.click("#colsbtn"); pg.wait_for_selector("#colsdlg[open]"); frames(pg, 2)
        def clean():
            opened(); pg.keyboard.press("Escape"); frames(pg, 3)
            assert not pg.evaluate(ASK) and not pg.evaluate(OPEN), "nothing typed: Esc closes at once"
        step("nothing typed: Esc closes without a question", clean)
        def typed():
            opened(); pg.fill("#colsnew", "Extraction day"); pg.keyboard.press("Escape"); frames(pg, 3)
            assert pg.evaluate(ASK) and "unsaved" in pg.inner_text("#asktxt"), "Esc did not ask"
            pg.click("#askno"); frames(pg, 3); assert pg.evaluate(OPEN) and pg.input_value("#colsnew") == "Extraction day", "No must keep the dialog and the text"
            pg.mouse.click(4, 4); frames(pg, 3); assert pg.evaluate(ASK), "a click outside did not ask"
            pg.click("#askno"); frames(pg, 3); assert pg.evaluate(OPEN)
            x = pg.locator("#colsdlg [data-dlgx], #colsdlg button.x").first; x.click(); frames(pg, 3); assert pg.evaluate(ASK), "the X did not ask"
            pg.click("#askok"); frames(pg, 3); assert not pg.evaluate(OPEN), "Yes closes"
        step("typed and not added: Esc, a click outside and the X ask; No keeps it, Yes closes", typed)
        def reopened():
            clean()
        step("a reopened dialog starts clean", reopened)
        def added():
            opened(); pg.fill("#colsnew", "Batch day"); pg.click("#colsadd"); frames(pg, 3)
            pg.keyboard.press("Escape"); frames(pg, 3); assert not pg.evaluate(ASK) and not pg.evaluate(OPEN), "an added column is kept: no question"
        step("Add keeps the work: no question afterwards", added)
        def untracked():
            pg.evaluate("(() => { const d = document.createElement('dialog'); d.id = 'plain'; d.innerHTML = '<input id=\"plainin\">'; document.body.append(d); d.showModal(); })()")
            pg.fill("#plainin", "3"); pg.keyboard.press("Escape"); frames(pg, 3)
            assert not pg.evaluate(ASK) and not pg.evaluate("document.getElementById('plain').open"), "a dialog without data-track never asks"
        step("a dialog without data-track closes with Esc as before", untracked)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
