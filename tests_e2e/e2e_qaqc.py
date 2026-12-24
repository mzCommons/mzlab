"""QA/QC panel: low resolution (only the standards chosen and the blanks, no Δppm), high resolution (Δppm, mass accuracy), sample/blank ratio."""
# covers: mzlab/web/qaqc.js, mzlab/web/qaqc-corpo.js, mzlab/web/features.js, mzlab/web/rapporto.js, mzlab/web/rapporto-corpo.js, mzlab/qaqc.py
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth
import numpy as np
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_qaqc.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))

D = HERE / "shots" / "qaqc_tmp"; D.mkdir(parents=True, exist_ok=True)
ds.full_scan(D / "S_t0.mzML", 0, np.random.default_rng(1)); ds.full_scan(D / "S_t30.mzML", 30, np.random.default_rng(2))
rng = np.random.default_rng(3)
ds._write(D / "Blank_1.mzML", [ds._spec(i, 0.5 + i * 0.0175, list(rng.uniform(120, 480, 45)), list(rng.lognormal(np.log(4e3), 0.9, 45))) for i in range(1111)], [])
ds.full_scan(D / "N_t0.mzML", 0, np.random.default_rng(4), neg=True)
ds.mrm(D / "M_t0.mzML", 1e5, np.random.default_rng(5), 1)
H = synth("hrqaqc")

def load(pg, files, n):
    pg.set_input_files("#pick", [str(f) for f in files]); 
    pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length>={len(files)}", timeout=120000); pg.wait_for_timeout(1500)
    open_first(pg)
    try: pg.wait_for_function(f"typeof E!=='undefined' && E.files.length>={n}", timeout=60000)
    except TimeoutError: print(pg.evaluate("[S.view, !!S.sess, typeof E, document.body.innerText.slice(0,400)]")); raise
    ready(pg)

def add(pg, mz, rt, kind=None):
    pg.fill("#qq-in", mz); pg.fill("#qq-rt", rt)
    if kind: pg.select_option("#qq-kind", kind)
    pg.click("#qq-addb"); pg.wait_for_selector("#qq-res .qq-ion table", timeout=60000); ready(pg)

r = Run(port=8931, wd="/tmp/wdqaqc")
try:
    with sync_playwright() as p:
        pg = r.page(p, qaqc=True)
        # the files open in the order of the drop: the blank first, so that the series reads blank, sample, sample
        load(pg, [D / "Blank_1.mzML", D / "S_t0.mzML", D / "S_t30.mzML"], 3)
        def lr_panel():
            pg.evaluate("localStorage.removeItem('mzlab.qaqc')"); drawer(pg, "qaqc"); pg.wait_for_selector("#sb-panel-qaqc select[data-role]")
            roles = pg.evaluate("Array.from(document.querySelectorAll('#sb-panel-qaqc select[data-role]')).map(s=>[s.dataset.role,s.value])")
            assert dict(roles)["Blank_1.mzML"] == "blank" and dict(roles)["S_t0.mzML"] == "sample", roles
            assert pg.locator("#qq-kind").count() == 0                                         # LR: standards only, no list of known ions
        step("LR: types guessed from the names, no «known ion» choice", lr_panel)
        def lr_std():
            add(pg, "194.2", "14.3")
            hdr = pg.evaluate("Array.from(document.querySelectorAll('#qq-res th')).map(x=>x.textContent)")
            assert "Δppm" not in hdr and "RT" in hdr and "ΔRT" in hdr, hdr
            rows = pg.evaluate("QAQC.results.ions[0].r.rows.map(x=>x&&[x.rt,x.area])")
            assert abs(rows[1][0] - 14.3) < 0.1 and rows[1][1] > 1e5 and (rows[0] is None or rows[0][1] < 0.01 * rows[1][1]), rows        # the blank (first by name) has only noise
            assert pg.evaluate("QAQC.results.ions[0].r.mass_accuracy") is None
            assert pg.evaluate("QAQC.results.ions[0].r.rows.slice(1).every(x => x.limits === 'peak' && x.line[2] - x.line[0] < 0.8)"), "the area is that of the peak, not of the window of 1 min"
            assert ("*" in pg.inner_text("#qq-res table")) == pg.evaluate("QAQC.results.ions[0].r.rows.some(x => x && x.limits === 'window')"), "a star says where the whole window was measured"
            assert pg.locator("#qq-res svg.qq-chart").count() == 2
        step("LR: RT, area and relative area of a standard along the series; the blank empty; two charts", lr_std)
        def lr_ratio():
            pg.fill("#qq-rin", "194.2"); pg.fill("#qq-rrt", "14.3"); pg.select_option("#qq-thr", "10")
            pg.click("#qq-rform button[type=submit]"); pg.wait_for_selector("#qq-rres table", timeout=60000)
            q = pg.evaluate("QAQC.results.ratio.r.ratio")
            assert q["threshold"] == 10 and q["rows"][0] is None and q["rows"][1]["ratio"] > 100 and q["rows"][1]["at_least"], q
        step("sample/blank ratio at 10:1 (far above the blank)", lr_ratio)
        def lr_role_fix():
            pg.select_option("select[data-role='S_t30.mzML']", "qc"); ready(pg); pg.wait_for_timeout(600)
            assert pg.evaluate("QAQC.results.ions[0].roles.join()") == "blank,sample,qc"
            wait_for_js(pg, "NB.session.some(x=>x.file==='S_t30.mzML' && x.kind==='qc')")                 # remembered in the notebook (samples/1), not in mzlab.qaqc
        step("a type corrected by hand is used and remembered", lr_role_fix)
        types = "Array.from(document.querySelectorAll('#sb-panel-qaqc select[data-role]')).map(s=>s.dataset.role+'='+s.value).join()"
        def lr_ratio_follows():
            pg.select_option("select[data-role='S_t30.mzML']", "blank"); wait_for_js(pg, "QAQC.results.ratio.roles.join()=='blank,sample,blank'")
            assert pg.evaluate("QAQC.results.ratio.r.ratio.rows[1].ratio") < 100, "the strong new blank is in the mean of the blanks"
            pg.fill("#qq-win", "0.4"); pg.press("#qq-win", "Tab"); wait_for_js(pg, "QAQC.results.ratio.r.win===0.4 && QAQC.results.ions[0].r.win===0.4")
        step("the ratio follows a type and the RT window changed in the panel", lr_ratio_follows)
        def lr_follow():
            pg.fill("#qq-in", "200."); pg.focus("#qq-in")                                       # being typed
            pg.evaluate("samplesEdit([{file:'S_t30.mzML',role:'qc'}])"); wait_for_js(pg, types + "==='Blank_1.mzML=blank,S_t0.mzML=sample,S_t30.mzML=qc' && QAQC.results.ratio.roles.join()=='blank,sample,qc'")
            pg.evaluate("removeFile(E.files.find(f=>f.file==='S_t0.mzML'))")
            wait_for_js(pg, types + "==='Blank_1.mzML=blank,S_t30.mzML=qc' && QAQC.results.ions[0].files.length===2 && QAQC.results.ratio.files.length===2")
            wait_for_js(pg, "['#qq-res','#qq-rres'].every(b=>document.querySelectorAll(b+' tbody tr').length===2)")
            assert pg.input_value("#qq-in") == "200." and pg.evaluate("document.activeElement.id") == "qq-in", "what is being typed stays"
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, types + ".split(',').length===3 && QAQC.results.ions[0].files.length===3"); pg.fill("#qq-in", "")
        step("the open panel follows a file removed and taken back, and a type changed in the Samples table", lr_follow)
        def lr_race():
            # the first answer is held until the second one has come: it must not replace it
            pg.evaluate("""() => { const real = window.fetch; let held = false; window.fetch = (u, ...o) => !held && String(u).includes('api/qaqc?') ? (held = true, new Promise(ok => { window.__free = () => { window.fetch = real; ok(real(u, ...o)); }; })) : real(u, ...o); }""")
            done = pg.evaluate("""async () => { QAQC.state.win = 0.3; const a = QAQC.run(); QAQC.state.win = 0.5; await QAQC.run(); window.__free(); const old = await a; return [old.ions[0].r.win, QAQC.results.ions[0].r.win]; }""")
            assert done == [0.3, 0.5], done
        step("a late answer does not replace a newer one", lr_race)
        def report(hr):
            import json
            with pg.expect_download() as d: pg.evaluate("RAPPORTO.export('json')")
            rep = json.load(open(d.value.path(), encoding="utf-8"))
            assert rep["format"] == "mzreport/1" and rep["high_resolution"] is hr and rep["program"]["name"], rep.keys()
            shas = pg.evaluate("E.files.map(f=>f.sha256)")
            assert [f["sha256"] for f in rep["study_design"]["files"]] == shas and all(len(x) == 64 for x in shas)       # the fingerprint of the workflow file
            assert rep["qaqc"]["ions"] and rep["acquisition"] and rep["processing"]["parameters"]["qaqc"]["ions"]
            assert ("confidence_levels" in rep) is hr
            with pg.expect_download() as d: pg.evaluate("RAPPORTO.export('html')")
            h = open(d.value.path(), encoding="utf-8").read()
            pos = [h.index(f"{n}. ") for n in (1, 2, 3, 4)]
            assert pos == sorted(pos) and "<h2>1. " in h and "<h2>4. " in h and "SHA-256" in h, pos          # NORMAN order
            assert ("<h2>5. " in h) is hr and "script" not in h.lower().replace("<meta", "")
            return rep
        def lr_report():
            rep = report(False)
            assert any(x["role"] == "blank" for x in rep["study_design"]["files"]) and rep["qaqc"]["sample_blank_ratio"]["threshold"] == 10
            ratio = rep["qaqc"]["sample_blank_ratio"]
            assert ratio["limits"][1] == "peak" and len(ratio["limits"]) == len(ratio["areas"]), ratio["limits"]
            # an area of the whole window and an ion that failed are both said in the page
            h = pg.evaluate("""async () => { const r = await RAPPORTO.build(), q = r.qaqc.sample_blank_ratio; r.qaqc.ions = [{ label: "X1", function: "internal standard", mz: 300.1, rt: 5, error: "no index" }]; q.limits = q.limits.map(() => "window"); return RAPPORTO.html(r); }""")
            assert "no index" in h and h.count(" *</td>") == len(ratio["areas"]) and h.count("* No peak limits") == 1, h[-2500:]
        step("LR: study report (JSON and HTML) with SHA-256, instrument, parameters, QA/QC, NORMAN order", lr_report)

        r.close(); r = Run(port=8933, wd="/tmp/wdqaqcneg"); pg = r.page(p, qaqc=True)
        load(pg, [D / "N_t0.mzML"], 1)
        def neg_formula():
            drawer(pg, "qaqc"); pg.wait_for_selector("#qq-add"); add(pg, "C10H12N2O3S", "5")
            want, other = pg.evaluate("Promise.all(['[M-H]-','[M+H]+'].map(a=>getFormula('C10H12N2O3S',a).then(j=>j.mz)))")
            got = pg.evaluate("QAQC.state.ions[0].mz")
            assert got == want and abs(got - other) > 1.9, (got, want, other)
        step("negative mode: a formula is read as [M-H]-", neg_formula)

        r.close(); r = Run(port=8934, wd="/tmp/wdqaqcmrm"); pg = r.page(p, qaqc=True)
        load(pg, [D / "M_t0.mzML"], 1)
        def no_series():
            drawer(pg, "qaqc"); pg.wait_for_selector("#qq-roles td")
            assert pg.inner_text("#qq-roles") == pg.evaluate("I18N.t('qaqc.err.nofiles')")
        step("an MRM file alone: the panel says at once that it needs Full Scan files", no_series)

        r.close(); r = Run(port=8932, wd="/tmp/wdqaqchr"); pg = r.page(p, qaqc=True)
        load(pg, [H / ds.HR_NAMES["exploris"], H / ds.HR_NAMES["fusion"]], 4)
        def hr_panel():
            assert pg.evaluate("BANCO.on()")
            drawer(pg, "qaqc"); pg.wait_for_selector("#qq-kind")
            add(pg, "346.1218", "10.5", "known")
            rows = pg.evaluate("QAQC.results.ions[0].r.rows.map(x=>x&&x.dppm)")
            assert rows[0] is not None and abs(rows[0]) < 2.5 and rows[1] is not None and 1.0 < rows[1] < 5.0, rows       # Exploris ~0, Fusion +3 ppm
            ma = pg.evaluate("QAQC.results.ions[0].r.mass_accuracy")
            assert ma and ma["max_abs"] >= 1.0 and ma["n"] == 2, ma
            assert "Δppm" in pg.evaluate("Array.from(document.querySelectorAll('#qq-res th')).map(x=>x.textContent)")
            text = pg.inner_text("#qq-res")
            assert "#MS" not in text, "the table shows the names of the file list: " + text[:300]
            assert "per file" not in text, "two files have no RT drift: " + text[:300]
        step("HR: Δppm per file and mass accuracy (mean, maximum) of a known ion", hr_panel)
        def hr_report():
            rep = report(True)
            assert rep["qaqc"]["ions"][0]["mass_accuracy"]["n"] == 2 and rep["confidence_levels"] == []
        step("HR: report with mass accuracy and the section of the confidence levels", hr_report)
finally:
    r.close()
for s in steps: print(s)
print("ERRORS", [e for e in r.errs if e[0] != "console.warning"][:5])
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
