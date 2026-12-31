"""Second load (demo files): the panels already open stay on their files, with data, when a second group of files is loaded (the list is reopened file by file; the files not back yet keep their index by name)."""
# covers: mzlab/web/tabs.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
ES = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
def specs(pg): return "E.panels.filter(p => p.tab === 'ms2' && p.type === 'spec')"
r = Run(port=8898, wd="/tmp/wd_ms2ric")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [str(ES / f"MS2-{t}min.mzML") for t in (15, 60)])
        pg.click("text=Load data"); ready(pg)
        open_ms2(pg); pg.locator('#flst [data-pg="229.1"]').dblclick(); wait_for_js(pg, f"{specs(pg)}.length >= 1"); ready(pg)
        def second():
            pg.click("#addf"); pg.set_input_files("#pick", [str(ES / f"FullScan-{t}min.mzML") for t in (0, 5)])
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 2")
            pg.click("#opbtn"); wait_for_js(pg, "E.files.length === 4 && !(E.pending || []).length"); ready(pg)
            q = pg.evaluate(f"{specs(pg)}.map(p => [E.files[p.k].label, p._a && p._a.data ? p._a.data.length : 0])")
            assert len(q) == 1 and q[0][0] == "MS2-15min" and q[0][1] >= 1, q
            # the tab of the first file added later opens (e2e_carica_scheda); the MS2 panels checked above stay on their files
            assert pg.evaluate("E.files[E.cur].label") == "FullScan-0min", "the active file is the first new one"
        step("second load: MS2 panels stay on their files and keep data", second)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
r.report() if bad else None
sys.exit(1 if bad else 0)
