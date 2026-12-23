"""The integration table names the file or folder the user opened. A maker's folder (Agilent «Example.D») is listed under an mzML name inside mzLab: the CSV and the Excel sheet say
«Example.D» for it and keep the name of a real mzML, before and after a reload of the page (WORKBOOK-FILE-ALIAS). Synthetic folder of tools/agilent_sintetico.py."""
# covers: mzlab/web/integrazioni-tracce.js, mzlab/web/rust-nativo.js, mzlab/web/rust-worker.js, mzlab/web/lr.js, mzlab/web/rust-bridge-info.js
import csv, io, os, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import agilent_sintetico
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
XP = "E.panels.find(p=>p.type==='xic')"
ROWS = "document.querySelectorAll('#manint-b > table tbody tr').length"
tmp = Path(tempfile.mkdtemp(prefix="source_e2e_")); agilent_sintetico.write_old(tmp, "Example.D", 60, gc=True)
MZML = mz("B_FullMass-t0"); REAL = Path(MZML).name


def names(pg):
    """The `file` column of the table of the traces (CSV of the engine) and the texts of the Excel sheet of the card, without repeats."""
    pg.evaluate("(h => { if (h.getAttribute('aria-expanded') !== 'true') h.click(); })(document.querySelector('#manint-h'))")
    wait_for_js(pg, f"{ROWS} >= 2", timeout=60000)
    table = list(csv.DictReader(io.StringIO(pg.evaluate("MANTR.csv()"))))
    with pg.expect_download() as d: pg.click("#manint [data-xlsx]")
    cells = {c[1] for row in xlsx_rows(d.value.path()) for c in row if c}
    return sorted({r["file"] for r in table}), {c for c in cells if isinstance(c, str)}


def right(pg):
    files, cells = names(pg)
    assert files == sorted(["Example.D", REAL]), files
    assert "Example.D" in cells and REAL in cells and "Example.mzML" not in cells, sorted(c for c in cells if "xample" in c or c == REAL)


r = Run(port=free_port(), wd=str(tmp / "wd"))
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [MZML]); pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=1", timeout=60000)
        pg.set_input_files("#pickdir", str(tmp / "Example.D")); pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=2", timeout=60000); ready(pg)
        def integrate():
            pg.evaluate("E.files.forEach(f => f.vis = true); syncBrowse(); redrawAll()"); ready(pg)      # at first load only the first file is drawn
            pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:300,w:290,label:'wide'}]})"); pg.wait_for_function(f"(()=>{{const p={XP};return !!(p && p._a && p._a.sr && p._a.sr.length>=2)}})()", timeout=60000)
            pg.evaluate(f"(()=>{{const p={XP};p.sr=p._a.sr;for(const s of p._a.sr){{const t=s.x||s.t||s.rt,n=t.length;addInt(p,s,t[Math.floor(n*.2)],t[Math.floor(n*.8)])}}}})()")
            wait_for_js(pg, "!!document.querySelector('#manint-h')", timeout=60000)
        step("the traces of the folder and of the mzML are integrated", integrate)
        step("CSV and Excel name the folder that was opened and the real mzML", lambda: right(pg))
        def reopened():
            pg.reload(); pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=2", timeout=60000); ready(pg)
            if not pg.evaluate("!!document.querySelector('#manint-h')"): integrate()
            right(pg)
        step("the same after a reload of the page", reopened)
        step("no page errors", lambda: (lambda e: e and (_ for _ in ()).throw(AssertionError(e)))([x for x in r.errs if x[0] == "pageerror"]))
finally:
    r.close()
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
