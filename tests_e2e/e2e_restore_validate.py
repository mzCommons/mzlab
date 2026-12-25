# e2e_restore_validate: saved page state is checked before use. A restored file colour that is not #rrggbb never reaches a style attribute, and stored keys named like
# Object.prototype members ("constructor") are not read as dictionary entries (palette, time unit, map density, concentration unit). The page keeps working.
import os, sys, tempfile, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "tools"))
from pathlib import Path
from lib import *
import numpy as np, dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
tmp = Path(tempfile.mkdtemp(prefix="restore_"))
src = tmp / "sample.mzML"; ds.full_scan(src, 0, np.random.default_rng(1))
BAD_COLOR = 'red;" onmouseover="window.__xss=1" x="'
r = Run(port=8848, wd="/tmp/wd_restore_validate")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.evaluate("window.__xss = 0")
        pg.set_input_files("#pick", [str(src)])
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=1")
        pg.click("text=Load data"); ready(pg)
        def hostile_session():
            assert pg.evaluate("E.panels.length") >= 1, "no panel open: the restore would stop before the colours"
            pg.evaluate("""c => { const f = E.files[0]; NB.ui = { tab: E.tab, cur: 0, panels: E.panels.map(panelRec), files: [{ file: f.file, label: f.label, vis: true, color: c }] }; restoreUi(); }""", BAD_COLOR)
            col = pg.evaluate("E.files[0].color")
            assert "onmouseover" not in col, col
            assert pg.evaluate("window.__xss") == 0
            assert not pg.evaluate("document.querySelector('[onmouseover]')"), "an attribute broke out of the style"
        step("a hostile colour of a restored file is dropped", hostile_session)
        def good_color():
            pg.evaluate("""() => { const f = E.files[0]; NB.ui = { tab: E.tab, cur: 0, panels: E.panels.map(panelRec), files: [{ file: f.file, label: f.label, vis: true, color: '#12ab34' }] }; restoreUi(); }""")
            c = pg.evaluate("E.files[0].color"); assert c == "#12ab34", c
        step("a #rrggbb colour is kept", good_color)
        def proto_keys():
            pg.evaluate("""() => { const K = n => NOMI.KEY(n);
              localStorage.setItem(K('prefs'), JSON.stringify({ v: 2, pal: 'constructor' }));
              localStorage.setItem(K('tunit'), 'constructor');
              localStorage.setItem(K('map'), JSON.stringify({ dens: 'constructor' })); }""")
            pg.reload(); pg.set_input_files("#pick", [str(src)])
            wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=1")
            pg.click("text=Load data"); ready(pg)
            assert pg.evaluate("typeof UIP.pal === 'string' && Object.hasOwn(PALS, UIP.pal)"), "palette"
            assert pg.evaluate("Object.hasOwn(TIME_UNITS, tunitGet())"), "time unit"
            pg.evaluate("tunitSet('constructor')")
            assert pg.evaluate("Object.hasOwn(TIME_UNITS, tunitGet())"), "time unit set"
            assert pg.evaluate("timeShown(60, 'constructor')") == 60, "unknown unit reads as minutes"
        step("`constructor` as stored palette, time unit or map density is ignored", proto_keys)
        def page_ok():
            assert not [e for e in r.errs if "TypeError" in str(e)], r.errs
        step("no script error", page_ok)
finally:
    r.close(); r.report(); shutil.rmtree(tmp, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
