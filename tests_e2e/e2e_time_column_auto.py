"""The Time column of the loading table shows only with evidence: a time read from a file name, or the user's choice in the Columns dialog. Synthetic files.
Run from the repo root: python3 tests_e2e/e2e_time_column_auto.py"""
# covers: mzlab/web/shell.js, mzlab/web/columns-samples.js, mzlab/web/conversione.js, mzlab/web/lang/en/load.js
import sys, os, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
lib.AUTO_TIMES = False       # only the names may give a time
from lib import *
import synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
tmp = Path(tempfile.mkdtemp(prefix="tcol_"))
def make(names):
    out = []
    for k, n in enumerate(names):
        p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, seed=k); out.append(str(p))
    return out
TIME_TH = "#flist thead th.num:has(#tunit)"
r = Run(port=8830 + 160, wd="/tmp/wd_tcol")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, make(["Alpha", "Beta"]))
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.length >= 2 && ST.files.every(f => f.prop)", timeout=30000)
        lib.show_table(pg); pg.wait_for_selector("#colsbtn", timeout=15000)
        def none():
            assert pg.evaluate("ST.files.every(f => f.time == null)"), "the names carry no time"
            assert pg.locator(TIME_TH).count() == 0 and pg.locator("#flist input[data-k=time]").count() == 0, "no Time column"
            assert pg.locator("#flist col.c-tim").count() == 0, "no Time col"
            cells = pg.evaluate("[...document.querySelectorAll('#flist thead th')].length"); row = pg.evaluate("document.querySelector('#flist tbody tr').children.length")
            assert cells == row, (cells, row)
        step("names without a time token give no Time column", none)
        def add():
            pg.click("#colsbtn"); pg.wait_for_selector("#colsdlg[open]")
            assert not pg.is_checked("#colsdlg [data-ctime]")
            pg.check("#colsdlg [data-ctime]"); pg.click("#colsclose")
            assert pg.locator(TIME_TH).count() == 1 and pg.locator("#flist input[data-k=time]").count() == 2, "Time added from Columns"
        step("Columns adds it, with an empty cell per file", add)
        def keep():
            pg.evaluate("nbSave()"); pg.reload(); pg.wait_for_function("typeof NB !== 'undefined' && NB.sampleCols && NB.sampleCols.time === true", timeout=30000)
        step("the choice is saved", keep)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
sys.exit(1 if bad else 0)
