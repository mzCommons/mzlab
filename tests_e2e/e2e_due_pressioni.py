"""A file with two pressure traces lists both in the chromatogram selector (the second used to hide under the first); two files with one pump each share
one row (the second file's pressure used to be listed again under its own name), and a panel saved on that second row moves to the shared one."""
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
        def one_row():
            for i, n in enumerate(("ONE_A", "ONE_B")): ds.full_scan(D / f"{n}.mzML", 0, np.random.default_rng(4 + i), pressure=True)
            q = r.page(p); q.set_input_files("#pick", [str(D / "ONE_A.mzML"), str(D / "ONE_B.mzML")]); q.wait_for_selector("#pick", state="attached")
            q.click("text=Load data"); ready(q)
            q.evaluate("E.files.forEach(f => { f.vis = true; }); renderFileList(); redrawAll()"); q.evaluate("addPanel('chrom',{tab:'full',kind:'tic'})"); ready(q)
            P = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')"
            rows = f"[...{P}.el.querySelectorAll('.can-row[data-kind]')].map(o=>o.dataset.kind).filter(k=>k==='press'||k.startsWith('an:'))"
            assert q.evaluate("E.files.length") == 2 and q.evaluate(rows) == ["press"], q.evaluate(rows)
            pid = q.evaluate("E.files[1].analog.find(a=>a.kind==='pressure').id")
            q.evaluate(f"id => {{ const p={P}; p.kind='an:'+id; ctl(p); draw(p); }}", pid); ready(q)
            assert q.evaluate(f"{P}.kind") == "press" and q.evaluate(rows) == ["press"], q.evaluate(f"{P}.kind")
            wait_for_js(q, f"{P}._a?.sr?.filter(s=>s.key.startsWith('a|')).length === 2")
        step("two files with one pump each: one pressure row, both curves drawn", one_row)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
