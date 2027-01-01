"""A DDA file saved as PROFILE (survey scans and MS2): the MS2 panel holds the peaks and draws the line apart, its MGF is the one `mzlab-cli spectrum export` writes
of the same scan, its library query has the peaks of the scan, and «Identify all» reads the file. The points of the profile once stood for peaks.
And the neutral loss of a spectrum panel is measured from the precursor of the scan, not from the rounded one of its menu."""
# covers: mzlab/web/dda.js, mzlab/web/peak-info.js, mzlab/web/workflow-files.js, mzlab/web/libreria-finestra.js, crates/mzlab-core/src/hrscans.rs
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import json, subprocess
from lib import *
from cli_cmd import cli_command
from lib_hr import ds, load, np
step = steps = Steps()
D = HERE / "shots" / "ddaprof_tmp"; D.mkdir(parents=True, exist_ok=True)
f = D / "HR_DDA-Profile-t30.mzML"; ds.hr_dda(f, np.random.default_rng(31), "exploris", profile="all")
PANEL = "E.panels.find(p=>p.type==='spec'&&p.dda!=null&&p.level===2)"
def ions(text):
    """(m/z, intensity) of the peak lines of an MGF."""
    return [tuple(map(float, x.split()[:2])) for x in text.splitlines() if x[:1].isdigit()]
r = Run(port=8983, wd="/tmp/wdddaprof")
try:
    with sync_playwright() as p:
        pg = r.page(p); load(pg, [f], 4000, 2)
        # no MS2 starts from the survey scan shown at first: one is opened, as a click on its flag does
        pg.evaluate("(async()=>{const s=E.panels.find(p=>p.duo!=null),D=await DDA.get(s.k);await DDA.selectMs2(E.panels.find(p=>p.id===s.duo),D.sid[20])})()")
        wait_for_js(pg, f"(()=>{{const p={PANEL};return !!(p&&p._a&&p._a.data&&p._scan)}})()", 60000); ready(pg)
        got = pg.evaluate(f"(()=>{{const p={PANEL},d=p._a.data[0].d;return {{no:p._scan.no,mode:d.mode,n:d.mz.length,line:(d.pmz||[]).length,q:LIB.queryOf(p).peaks.length}}}})()"); print(got)
        def panel():
            # 12 peaks at most a scan (4 fragments and 8 of noise, more with a co-isolated ion), nine points each
            assert got["mode"] == "profile" and 0 < got["n"] < 25 and got["line"] > 4 * got["n"] and got["q"] == got["n"], got
        step("the MS2 panel holds the peaks of the scan, the line apart, and the library is asked with the peaks", panel)
        def mgf():
            with pg.expect_download() as dl: pg.evaluate(f"WORKFLOW.exportSpectrumMgf({PANEL})")
            site = ions(open(dl.value.path(), encoding="utf-8").read())
            cli = subprocess.run([*cli_command(), "spectrum", "export", str(f), "--scan", str(got["no"]), "--format", "mgf"], capture_output=True, text=True, cwd=ROOT)
            assert cli.returncode == 0, cli.stderr[-300:]
            assert site and site == ions(cli.stdout), (len(site), len(ions(cli.stdout)), site[:4], ions(cli.stdout)[:4])
        step("the MGF of the panel has the peaks of `mzlab-cli spectrum export`", mgf)
        def identify():
            rec = pg.evaluate(f"(()=>{{const q=LIB.queryOf({PANEL});return {{prec:q.prec,peaks:q.peaks}}}})()")
            text = f"Name: Invented entry\nPrecursorMZ: {rec['prec']}\nPrecursor_type: [M+H]+\nIon_mode: Positive\nNum Peaks: {len(rec['peaks'])}\n" + "\n".join(f"{m} {y}" for m, y in rec["peaks"]) + "\n\n"
            pg.evaluate("(async t=>{await LIB.call('add',{file:new File([t],'invented.msp')})})(%s)" % json.dumps(text))
            pg.evaluate("LIB.identifyAll(E.files.find(f=>f.kind==='ms2').k)"); pg.wait_for_selector("#li-list tr.row", timeout=60000)
            assert "Invented entry" in pg.inner_text("#li-body"), pg.inner_text("#li-body")[:300]
        step("«Identify all» reads a file saved as profile", identify)
        def exact_precursor():
            # the menu of a spectrum panel keeps one decimal of the precursor: the neutral loss and the library query take the one the scan states
            pg.evaluate("""(async()=>{const D=await DDA.get(E.panels.find(p=>p.duo!=null).k),p=E.panels.find(p=>p.type==='spec'&&p.dda==null);
              window._want={prec:D.prec[20],menu:Math.round(D.prec[20]*10)/10,id:p.id};
              Object.assign(p,{level:2,prec:_want.menu,r0:D.rt[20]-0.001,r1:D.rt[20]+0.001,si:null,sid:null,avg:null,all:false,zoom:null});await draw(p)})()""")
            one = "E.panels.find(p=>p.id===_want.id)"
            wait_for_js(pg, f"(()=>{{const p={one};return !!(p._a&&p._a.data[0].d.mz.length&&p._a.data[0].d.scans===1&&p._a.data[0].prec===_want.menu)}})()", 60000); ready(pg)
            w = pg.evaluate(f"(()=>{{const p={one},r=TABPICCHI.indexedRows(p);return {{..._want,q:LIB.queryOf(p).prec,rows:r.body.map(b=>[+b[0],+b[4]])}}}})()")
            assert w["prec"] != w["menu"] and w["q"] == w["prec"], w
            assert w["rows"] and all(abs(w["prec"] - m - loss) < 2e-4 for m, loss in w["rows"]), w
            ref = pg.evaluate(f"(()=>{{const p={one};p.cv.focus();p.cv.dispatchEvent(new KeyboardEvent('keydown',{{key:'p',bubbles:true}}));return p.meas&&p.meas.ref}})()")
            assert ref == w["prec"], (ref, w["prec"])      # «p» starts the ruler there too
        step("the neutral loss and the library query take the precursor of the scan, not the rounded one of the menu", exact_precursor)
finally:
    r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -- " + s))
bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
for e in bad: print("ERR", e)
sys.exit(1 if any(s != "ok" for _, s in steps) or bad else 0)
