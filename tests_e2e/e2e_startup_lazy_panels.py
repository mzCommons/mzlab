"""Panels read on first use (STARTUP-WEIGHT-TRIM): the start of the page does not ask for the `-corpo.js` half of the time profile, the study report and
QA/QC; each arrives, once, at the first use of its tool from a cold page, and the tool then works."""
# covers: mzlab/web/profilo.js, mzlab/web/profilo-corpo.js, mzlab/web/rapporto.js, mzlab/web/rapporto-corpo.js, mzlab/web/qaqc.js, mzlab/web/qaqc-corpo.js, mzlab/web/metodo-finestra.js
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_startup_lazy_panels.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))

EX = ROOT / "mzlab" / "web" / "esempi" / "FullScan-15min.mzML"
r = Run(port=8967, wd="/tmp/wd_lazy_panels")
try:
    with sync_playwright() as p:
        pg = r.page(p, qaqc=True)
        # the tags the loader put in the page: the service worker also fetches files, for its cache, and those are not a start-up cost
        tags = lambda n: pg.evaluate("n => [...document.scripts].filter(s => s.src.split('?')[0].endsWith('/static/' + n)).length", n)
        stage(pg, [EX]); open_first(pg); ready(pg)

        def cold():
            assert [n for n in ("profilo-corpo.js", "rapporto-corpo.js", "qaqc-corpo.js", "metodo-finestra.js", "metodo-m.js", "metodo-incl.js", "metodo-doc.js", "tour-hr.js", "aggiorna.js", "logo-piccone.js", "samples-panel.js") if tags(n)] == []
            wf = pg.evaluate("(() => { RAPPORTO.setCandidates([{ spectrum: 's', precursor: 1, level: '3' }]); const w = WORKFLOW.buildWorkflow(); return [w.candidates.length, w.parameters.qaqc.threshold]; })()")
            assert wf == [1, 3], wf
            assert not tags("rapporto-corpo.js") and not tags("qaqc-corpo.js"), "the workflow file needs neither"
        step("start with a file open: none of them is read; the workflow file has the candidates and the QA/QC state", cold)

        def report():
            with pg.expect_download() as d: pg.evaluate("RAPPORTO.export('json')")
            rep = json.load(open(d.value.path(), encoding="utf-8"))
            assert rep["format"] == "mzreport/1" and len(rep["study_design"]["files"]) == 1, rep.keys()
            assert tags("rapporto-corpo.js") == 1 and pg.evaluate("RAPPORTO.candidates().length") == 1, "the candidates noted before it was read are still there"
        step("the first report reads its script and keeps the candidates", report)

        def qaqc():
            drawer(pg, "qaqc"); pg.wait_for_selector("#sb-panel-qaqc select[data-role]")
            assert tags("qaqc-corpo.js") == 1
        step("the QA/QC panel is drawn at its first opening", qaqc)

        def profile():
            drawer(pg, "stat"); pg.wait_for_selector("#stat-profile #prof-form")
            order = pg.evaluate("[...document.querySelectorAll('#sb-panel-stat details.stat-sec')].map(d => d.dataset.s)")
            assert order.count("profile") == 1 and order.index("meta") < order.index("profile"), order
            assert tags("profilo-corpo.js") == 1
            pg.fill("#prof-mz", "194.2"); pg.fill("#prof-rt", "5"); pg.click("#prof-go"); ready(pg)
            wait_for_js(pg, "!document.querySelector('#prof-go').disabled && (!!PROFILO.result || !!document.querySelector('#prof-msg').textContent)")
        step("the time profile keeps its place in Statistics, is drawn at the first opening and answers", profile)

        def method():
            pg.evaluate("BARRA.close(false)"); b = pg.locator("#np-method")
            b.dispatch_event("pointerenter"); pg.wait_for_function("!!window.METHODWIN && typeof METODO_DOC !== 'undefined' && typeof METODO_M !== 'undefined'", timeout=15000)
            assert not pg.evaluate("document.querySelector('#bigdlg').open"), "the pointer only reads the scripts"
            b.dispatch_event("click"); pg.wait_for_selector("#bigdlg[open] #m-load-m", timeout=15000)
            assert tags("metodo-finestra.js") == 1 and tags("metodo-doc.js") == 1
            pg.evaluate("document.querySelector('#bigdlg').close()")
        step("the Method window: its scripts are read when the pointer reaches the button, the click opens it", method)

        def about():
            b = pg.locator("button.hq[data-help=header]"); b.dispatch_event("pointerenter"); pg.wait_for_function("document.querySelectorAll('script[src*=\"logo-piccone.js\"]').length === 1", timeout=15000)
            assert not pg.is_visible("#helppop"), "the pointer only reads the scripts"
            b.dispatch_event("click"); pg.wait_for_selector("#helppop.newinfo #uip-tour", timeout=15000)
            b.dispatch_event("click"); assert not pg.is_visible("#helppop"), "a second click closes it"
        step("the Info box: read when the pointer reaches its button, the click opens it", about)

        def clean():
            bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
            assert not bad, bad[:3]
        step("no errors in the console", clean)
finally:
    r.close()
for s in steps: print(s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
