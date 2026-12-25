"""QA/QC is hidden for now: with the switch off (default) nothing of it is in the DOM, the bar, «Altro», the palette, the tour or the notebook, a work
saved with it opens, and the console is quiet; with it on (?qaqc=1 / mzlab.dev.qaqc = 1) the button, the panel and the palette command are there."""
# covers: mzlab/web/qaqc.js, mzlab/web/qaqc-corpo.js, mzlab/web/features.js
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_qaqc_dormiente.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))

EX = ROOT / "mzlab" / "web" / "esempi" / "FullScan-15min.mzML"
HAS = "!!document.querySelector('#np-qaqc,#sb-panel-qaqc,[data-cmd=qaqc]')"

def palette(pg, q):
    pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
    pg.keyboard.press("Control+a"); pg.keyboard.type(q)
    # each key empties the list and asks the engine: the answer is a row or «Nothing found», whatever the load of the machine
    wait_for_js(pg, "document.querySelector('#pal-l [role=option]') || document.getElementById('paletta').innerText.includes('Nothing found')", 20000); pg.wait_for_timeout(250)
    t = pg.inner_text("#paletta"); pg.keyboard.press("Escape"); pg.wait_for_selector("#paletta", state="hidden"); return t

r = Run(port=8958, wd="/tmp/wd_qaqc_dorm")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1500, "height": 1000})
        stage(pg, [EX]); pg.click("text=Load data"); ready(pg)

        def spento():
            assert not pg.evaluate("window.FEATURES.qaqc") and not pg.evaluate(HAS), "no QA/QC element in the DOM"
            assert "QA/QC" not in pg.inner_text("#stbar"), pg.inner_text("#stbar")
            assert "QA/QC" not in open_search(pg); pg.keyboard.press("Escape")
        step("off (default): not in the DOM, the bar or Search's «Not in the bar»", spento)

        def palette_off():
            for q in ("qaqc", "QA/QC", "quality control", "report"):
                assert "QA/QC" not in palette(pg, q), q
            assert "Nothing found" in palette(pg, "qaqc")
            assert "Study report" in palette(pg, "report"), "the study report stays"
        step("off: the palette neither finds nor shows it; the study report stays", palette_off)

        def tour_notebook():
            assert "qaqc" not in pg.evaluate("JSON.stringify(NB)").lower()
            for tab in ("file", "calc", "losses", "lists", "stat"):
                drawer(pg, tab); assert "QA/QC" not in pg.inner_text("#sb-pane"), tab
            assert not pg.evaluate("(typeof TOUR!=='undefined'&&TOUR.steps?JSON.stringify(TOUR.steps):'')").count("qaqc")
            assert pg.evaluate("window.QAQC && typeof QAQC.roleOf") == "function", "roles (QC, dark) still work"
        step("off: not in the drawer, the tour or the notebook; the roles of the files remain", tour_notebook)

        def saved_work():
            """A bar left on QA/QC and a work saved with its ions, from when the panel was visible."""
            pg.evaluate("""() => { for (const k of ['lr', 'hr']) localStorage.setItem('mzlab.bar.' + k, JSON.stringify({ tab: 'qaqc', open: true, w: 320, last: 'qaqc' }));
                localStorage.setItem('mzlab.qaqc', JSON.stringify({ ions: [{ id: 1, label: '250.1', mz: 250.1, rt: 5, kind: 'is' }], thr: 10, win: 0.4 })); }""")
            pg.reload(); ready(pg)
            assert not pg.evaluate(HAS) and "QA/QC" not in pg.inner_text("body")
            wf = pg.evaluate("WORKFLOW.buildWorkflow()")
            assert wf["parameters"]["qaqc"]["ions"], "the saved ions are kept"
            assert pg.evaluate("wf => WORKFLOW.applyWorkflow(wf, 'saved.mzworkflow')", wf) is not False
            assert not pg.evaluate(HAS) and "QA/QC" not in pg.inner_text("body")
        step("off: a bar and a work saved with QA/QC open without it, and keep its ions", saved_work)

        def pulita():
            bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
            assert not bad, bad
        step("off: no errors in the console", pulita)
        r.close()

        r = Run(port=8959, wd="/tmp/wd_qaqc_dorm2"); pg = r.page(p, qaqc=True)
        pg.set_viewport_size({"width": 1500, "height": 1000})
        stage(pg, [EX]); pg.click("text=Load data"); ready(pg)

        def acceso():
            assert pg.evaluate("window.FEATURES.qaqc") and pg.locator("#stbar [data-cmd=qaqc]").count() == 1
            assert "QA/QC" in palette(pg, "qaqc")
            drawer(pg, "qaqc"); pg.wait_for_selector("#sb-panel-qaqc select[data-role]")
        step("on (mzlab.dev.qaqc = 1): button, palette command and panel", acceso)

        def one_file():
            pg.fill("#qq-in", "250.1"); pg.fill("#qq-rt", "5"); pg.click("#qq-addb")
            pg.wait_for_selector("#sb-panel-qaqc .qq-ion table")
            t = pg.inner_text("#sb-panel-qaqc .qq-ion")
            assert "per file" not in t, "one file has no RT drift: " + t[:300]
        step("one file: no line of the RT drift", one_file)

        def address():
            pg.goto(f"http://127.0.0.1:{r.port}/?qaqc=1"); pg.wait_for_function("window.FEATURES")
            assert pg.evaluate("window.FEATURES.qaqc")
            pg.goto(f"http://127.0.0.1:{r.port}/?qaqc=0"); pg.wait_for_function("window.FEATURES")
            assert not pg.evaluate("window.FEATURES.qaqc") and not pg.evaluate("!!document.querySelector('#sb-panel-qaqc')")
        step("?qaqc=1 shows it, ?qaqc=0 hides it", address)
        r.close()
except Exception as e:
    steps.append(("setup", "FAIL " + str(e)[:400]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for n, s in steps) else 0)
