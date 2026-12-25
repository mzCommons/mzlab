"""A file with two pressure traces lists both in the chromatogram selector, not only one (the second used to hide under the first)."""
# covers: mzlab/web/pannelli.js, mzlab/web/canali.js, mzlab/web/grafici.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
step = steps = Steps()
D = HERE / "shots" / "due_pressioni_tmp"; D.mkdir(parents=True, exist_ok=True)
F = D / "TWO_PRESS.mzML"; ds.full_scan(F, 0, np.random.default_rng(3), pressure="two")
r = Run(port=8866, wd="/tmp/wd_due_pressioni")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(F)]); pg.wait_for_selector("#pick", state="attached")
        pg.click("text=Load data"); ready(pg)
        def listed():
            a = pg.evaluate("E.files[0].analog"); assert len([x for x in a if x["kind"] == "pressure"]) == 2, a
        step("the file lists both pressure traces", listed)
        def selector():
            pg.evaluate("addPanel('chrom',{tab:'full',kind:'tic'})"); ready(pg)
            P = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')"
            kinds = pg.evaluate(f"[...{P}.el.querySelectorAll('.can-row[data-kind]')].map(o=>o.getAttribute('data-kind'))")
            assert "press" in kinds and any(k.startswith("an:") for k in kinds), kinds
        step("the chromatogram selector offers the first pressure and the second one apart", selector)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
