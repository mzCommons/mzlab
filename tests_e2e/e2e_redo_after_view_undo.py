"""Redo keeps its chain when an undo closed a panel and the redo opened it again: file choice of a spectrum, undo twice (the second one unticks the files and closes
the panel), redo twice: the panel is back and the file choice is redone (synthetic file with a positive and a negative Full Scan). A removed part is not ticked with
the other one, and the undo of an untick opens no panel for a file that has left the session."""
# covers: mzlab/web/lista-file.js, mzlab/web/explore.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
SP = "E.panels.find(p=>p.type==='spec')"
def gone(pg, k, left):
    """File k unticked, then removed, until the removal is final (6 s)."""
    pg.evaluate("k=>{const x=E.files[k];setVisOf([x],false);removeRow(x)}", k); wait_for_js(pg, f"E.files.length === {left}", 15000); ready(pg)
def spectrum(pg, what):
    """Waits for the spectrum panel; without it, the state of the page is in the message."""
    try: wait_for_js(pg, SP)
    except Exception: raise AssertionError(what + ": " + pg.evaluate("JSON.stringify([E.files.map(f=>[f.file,f.vis,f.gone,f._pre]),E.panels.map(p=>[p.type,p.k]),HIDDEN.all().map(h=>[h.rec.type,h.rec.k])])"))
def undo(pg, n):
    for _ in range(n): pg.evaluate("HISTORY.undo()"); frames(pg, 4); ready(pg)
r = Run(port=8905, wd="/tmp/wd105")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("C_POLALT-t0")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 1")
        pg.click("text=Load data"); ready(pg)
        # the automatic opening is no step (OPEN-UNDO-PHANTOM): the files are hidden and shown again, as with the ticks of the list
        pg.evaluate("setVisOf(E.files,false)"); wait_for_js(pg, f"!{SP}"); pg.evaluate("HISTORY.clear();setVisOf(E.files,true)"); spectrum(pg, "ticked again"); ready(pg)
        pg.locator(".pnl.spec .hd select").first.select_option(label="C_POLALT-t0 · Full Scan neg"); ready(pg)
        assert pg.evaluate(f"{SP}.k") == 1
        for _ in range(2): pg.click("#np-undo"); frames(pg, 4)
        assert pg.evaluate(f"!{SP}"), "the second undo closed the panel (files back to unticked)"
        pg.click("#np-redo"); spectrum(pg, "redo of the ticks"); ready(pg)
        assert pg.evaluate("!document.getElementById('np-redo').disabled"), "the file choice can still be redone"
        pg.click("#np-redo"); frames(pg, 4); ready(pg)
        assert pg.evaluate(f"{SP}.k") == 1, "the file choice is redone on the reopened panel"
        # one part removed, the row of the other clicked: the removed part stays unticked
        pg.evaluate("setVisOf(E.files,false)"); ready(pg); pg.evaluate("removeRow(E.files[1])"); ready(pg)
        pg.locator("#flst .fl[data-k='0'] .nm").click(); spectrum(pg, "the row of the part that stays"); ready(pg)
        assert pg.evaluate("[E.files[0].vis, !!E.files[1].vis, !!E.files[1].gone]") == [True, False, True], pg.evaluate("E.files.map(f=>[f.file,f.vis,f.gone])")
        # unticked, then removed for good: the undo of the untick has no file to show, so no panel comes back
        gone(pg, 0, 0); undo(pg, 2)
        assert pg.evaluate("E.panels.map(p=>p.type)") == [], "a panel came back without a file: " + str(pg.evaluate("E.panels.map(p=>p.type)"))
        assert pg.locator("#drop").is_visible(), "the drop area of the empty page"
        # the same with another file open: only its own panels stay, the MS2 spectrum does not come back on it
        pg.set_input_files("#pick", [mz("B_MS2-t15"), mz("B_FullMass-t10")]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 2", 60000); ready(pg)
        pg.evaluate("setVisOf(E.files,true)"); ready(pg); k = pg.evaluate("E.files.findIndex(f=>f.file.startsWith('B_MS2'))")
        assert pg.evaluate("k=>E.panels.some(p=>p.type==='spec'&&p.k===k)", k), "the MS2 file has its spectrum"
        gone(pg, k, 1); own = pg.evaluate("E.panels.map(p=>p.id)"); undo(pg, 1)
        assert pg.evaluate("E.panels.map(p=>p.id)") == own, f"{own} -> " + str(pg.evaluate("E.panels.map(p=>[p.id,p.type,p.k])"))
finally:
    r.close()
r.report() if r.errs else None
