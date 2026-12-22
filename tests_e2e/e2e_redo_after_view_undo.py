"""Redo keeps its chain when an undo closed a panel and the redo opened it again: file choice of a spectrum, undo twice (the second one unticks the files and closes
the panel), redo twice: the panel is back and the file choice is redone (synthetic file with a positive and a negative Full Scan)."""
# covers: mzlab/web/lista-file.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
SP = "E.panels.find(p=>p.type==='spec')"
r = Run(port=8905, wd="/tmp/wd105")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("C_POLALT-t0")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 1")
        pg.click("text=Load data"); ready(pg)
        # the automatic opening is no step (OPEN-UNDO-PHANTOM): the files are hidden and shown again, as with the ticks of the list
        pg.evaluate("setVisOf(E.files,false)"); wait_for_js(pg, f"!{SP}"); pg.evaluate("HISTORY.clear();setVisOf(E.files,true)"); wait_for_js(pg, SP); ready(pg)
        pg.locator(".pnl.spec .hd select").first.select_option(label="C_POLALT-t0 · Full Scan neg"); ready(pg)
        assert pg.evaluate(f"{SP}.k") == 1
        for _ in range(2): pg.click("#np-undo"); frames(pg, 4)
        assert pg.evaluate(f"!{SP}"), "the second undo closed the panel (files back to unticked)"
        pg.click("#np-redo"); wait_for_js(pg, SP); ready(pg)
        assert pg.evaluate("!document.getElementById('np-redo').disabled"), "the file choice can still be redone"
        pg.click("#np-redo"); frames(pg, 4); ready(pg)
        assert pg.evaluate(f"{SP}.k") == 1, "the file choice is redone on the reopened panel"
finally:
    r.close()
r.report() if r.errs else None
