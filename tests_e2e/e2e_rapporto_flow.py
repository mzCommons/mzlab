"""Report page of a Flow run (mzlab/web/rapporto-flow.js): the sections, the tables under the figure, the same HTML from the same JSON, the XSS escape, the toggles,
the JSON download, printing to PDF, axe-core and the time with 5000 features. The module is served alone (no engine needed) with a copy of the colours of the app."""
# covers: mzlab/web/rapporto-flow.js
import sys, os, json, tempfile, shutil, threading; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

ROOT = Path(__file__).resolve().parents[1]
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_rapporto_flow.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:1500]))

def run_doc(n_steps=3, n_params=2, rows=4):
    hx = lambda k: ("%064x" % k)
    st = [{"instance": f"s{i}", "step": "features.detect@1", "algorithm": "masstrace@1", "status": "error" if i == 2 else "ok", "ms": 100.5 * (i + 1),
           "params_sha256": hx(i), "params": [{"name": f"p{j}", "value": j * 1.5, "state": "estimated" if j == 0 else "fixed", **({"proof": {"hist": [1, 2]}} if j == 0 else {})} for j in range(n_params)]}
          for i in range(n_steps)]
    if n_steps > 2: st[2]["error_key"] = "err.x"
    return {"schema": "run-report/2", "engine": {"name": "mzLab", "version": "1.0", "platform": "native"}, "plan_sha256": hx(99),
            "inputs": [{"name": "<img src=x onerror=window.PWNED=1>.mzML", "bytes": 2048, "sha256": hx(1), "type": "mzml"}], "lists": [{"name": "lib.msp", "bytes": 10, "sha256": hx(2), "type": "library"}],
            "steps": st, "total_ms": round(sum(s["ms"] for s in st), 1), "levels": {"files": 1, "rows": 4, "auto": {"2a": 2, "3a": 1}, "other": {"1": 1}},
            "report": {"schema": "report/2", "rows": rows, "file": 2, "cells": {"detected": 5, "targeted": 0, "filled": 1, "absent": 2},
                       "qc": {"schema": "qc/2", "file": [{"file": "a.mzML", "detected": 3, "targeted": 0, "filled": 1, "absent": 0, "total_area": 1e6}],
                              "groups": [{"kind": "sample", "group": "g", "time_min": 0, "file": 2, "rows": 4, "median_cv": 0.12}], "standard_cv": None, "discarded": [{"rule": "blank", "rows": 1}]}}}

HOST = """<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="icon" href="data:,"><title>host</title><style>:root{--ink:#1a1a1a;--line:#999;--accent:#0072B2;--bad:#D55E00}body{background:#fff;margin:0}</style></head>
<body><main id="m"></main><script src="ordine.js"></script><script src="rapporto-flow.js"></script></body></html>"""
tmp = Path(tempfile.mkdtemp(prefix="rf_"))
shutil.copy(ROOT / "mzlab/web/rapporto-flow.js", tmp / "rapporto-flow.js"); shutil.copy(ROOT / "mzlab/web/ordine.js", tmp / "ordine.js"); (tmp / "index.html").write_text(HOST)      # saveBlob lives in ordine.js, loaded before it in the page
port = free_port()
srv = subprocess.Popen([sys.executable, str(Path(__file__).with_name("servi.py")), str(port), str(tmp)], cwd=str(ROOT), stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT)
try:
    import urllib.request
    for _ in range(100):
        try: urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=1).read(); break
        except Exception: threading.Event().wait(0.1)
    errs = []
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_page(accept_downloads=True)
        pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("console", lambda m: errs.append(m.text) if m.type in ("error", "warning") else None)
        pg.goto(f"http://127.0.0.1:{port}/")
        R = "RAPPORTO_FLOW.render(document.getElementById('m'), %s)"
        pg.evaluate(R % json.dumps(run_doc()))
        def sections():
            ids = pg.evaluate("[...document.querySelectorAll('section')].map(s => s.id)")
            assert ids == ["rf-summary", "rf-inputs", "rf-plan", "rf-timing", "rf-counts", "rf-qc"], ids
            assert pg.evaluate("document.querySelectorAll('h1').length") == 1
        step("the six sections, one column, one h1", sections)
        def tables():
            assert pg.evaluate("[...document.querySelectorAll('svg')].every(s => s.nextElementSibling && s.nextElementSibling.tagName === 'TABLE')")
            assert pg.evaluate("[...document.querySelectorAll('table')].every(t => t.querySelector('caption') && t.querySelector('th[scope=col]'))")
            assert pg.evaluate("document.querySelector('svg').getAttribute('role') === 'img' && !!document.querySelector('svg').getAttribute('aria-label')")
        step("every figure has its data table right under it; tables have caption and headers", tables)
        def content():
            t = pg.inner_text("#rf-counts"); assert "auto" in t and "2a" in t, t
            t = pg.inner_text("#rf-plan"); assert "estimated" in t and "fixed" in t and "err.x" in t, t
            t = pg.inner_text("#rf-qc"); assert "Median CV" in t and "blank" in t, t
        step("levels counted as auto, estimated/fixed parameters, the error key and the QC tables", content)
        def escape():
            assert pg.evaluate("window.PWNED") is None and "<img" in pg.inner_text("#rf-inputs")
        step("file names are escaped", escape)
        def same():
            a = pg.evaluate("document.getElementById('m').innerHTML")
            pg.evaluate(R % json.dumps(run_doc())); c = pg.evaluate("document.getElementById('m').innerHTML")
            norm = lambda s: " ".join(s.split())
            assert norm(a) == norm(c) and len(a) > 2000
            pg.evaluate(R % json.dumps({**run_doc(), "report": None})); assert "no table report" in pg.inner_text("#rf-qc")
            pg.evaluate(R % json.dumps(run_doc()))
        step("same JSON, same HTML (normalized innerHTML); a run with no table report says so", same)
        def toggle():
            pg.uncheck("input[data-sec=timing]"); assert pg.evaluate("document.getElementById('rf-timing').hidden") and not pg.is_visible("#rf-timing")
            pg.check("input[data-sec=timing]"); assert pg.is_visible("#rf-timing")
            pg.evaluate("RAPPORTO_FLOW.render(document.getElementById('m'), %s, {sections: {qc: false}})" % json.dumps(run_doc())); assert not pg.is_visible("#rf-qc")
            pg.evaluate(R % json.dumps(run_doc()))
        step("each section can be turned off and on", toggle)
        def download():
            with pg.expect_download() as d: pg.click("button[data-rf=json]")
            f = d.value; data = json.loads(Path(f.path()).read_text()); assert f.suggested_filename == "report.json" and data["schema"] == "run-report/2"
        step("Download JSON gives the run as it was given", download)
        def pdf():
            out = tmp / "r.pdf"; pg.pdf(path=str(out)); assert out.stat().st_size > 2000
            pg.emulate_media(media="print"); assert not pg.is_visible(".rf .bar"); pg.emulate_media(media="screen")
        step("printing to PDF works and the toolbar is left out of the print", pdf)
        def whole():
            # as in the app: a dark theme, a sidebar and a box that scrolls
            pg.evaluate("""() => { const r = document.documentElement.style; r.setProperty('--ink', '#e8eaed'); const n = document.createElement('nav'); n.id = 'side'; n.textContent = 'sidebar'; document.body.prepend(n);
              const m = document.getElementById('m'); m.style.cssText = 'height:300px;overflow:auto;position:fixed;inset:0'; }""")
            pg.evaluate(R % json.dumps(run_doc(12, 40)))
            pg.emulate_media(media="print"); pg.evaluate("dispatchEvent(new Event('beforeprint'))")
            q = pg.evaluate("""() => { const c = document.getElementById('rf-print'), s = e => getComputedStyle(e); return { side: s(document.getElementById('side')).display, main: s(document.getElementById('m')).display, h: c.offsetHeight, body: document.body.scrollHeight,
              text: s(c.querySelector('.tx')).fill, brk: s(c.querySelector('table')).breakInside, row: s(c.querySelector('tr')).breakInside, bar: s(c.querySelector('.bar')).display, ids: c.querySelectorAll('[id]').length } }""")
            assert q["side"] == q["main"] == q["bar"] == "none" and q["h"] > 5000 and q["body"] >= q["h"], q
            assert q["text"] == "rgb(0, 0, 0)" and q["brk"] == "auto" and q["row"] == "avoid" and q["ids"] == 0, q
            pg.emulate_media(media="screen"); pg.evaluate("dispatchEvent(new Event('afterprint'))"); assert pg.evaluate("!document.getElementById('rf-print') && !document.documentElement.className")
            pg.evaluate("() => { document.documentElement.removeAttribute('style'); document.getElementById('side').remove(); document.getElementById('m').removeAttribute('style'); }"); pg.evaluate(R % json.dumps(run_doc()))
        step("a print holds the whole report alone, in black, and long tables run over the pages", whole)
        def names_fit():
            d = run_doc(); d["steps"][0]["instance"] = "a_step_with_a_long_instance_name_of_forty"; pg.evaluate(R % json.dumps(d))
            assert pg.evaluate("(()=>{const s=document.querySelector('#rf-timing svg').getBoundingClientRect(),x=document.querySelector('#rf-timing .tx').getBoundingClientRect();return x.left>=s.left-1})()"); pg.evaluate(R % json.dumps(run_doc()))
        step("the longest step name fits beside its bar", names_fit)
        def paper_fit():
            # A4 with 10 mm of margin is 718 px wide: a long file name or parameter value goes to a new line, it does not push the last columns off the page
            d = run_doc(); d["inputs"][0]["name"] = "a_long_file_name_with_no_space_" * 5 + ".mzML"; d["steps"][0]["params"].append({"name": "long_value", "value": "x" * 400, "state": "fixed"})
            d["engine"]["modules"] = {"mzlab-cli": "ab" * 32}
            size = pg.viewport_size; pg.set_viewport_size({"width": 718, "height": 1000}); pg.evaluate(R % json.dumps(d))
            pg.emulate_media(media="print"); pg.evaluate("dispatchEvent(new Event('beforeprint'))")
            wide = pg.evaluate("[...document.querySelectorAll('#rf-print table')].filter(t => t.getBoundingClientRect().right > innerWidth + 1).map(t => t.caption.textContent)")
            text = pg.inner_text("#rf-print"); pg.evaluate("dispatchEvent(new Event('afterprint'))"); pg.emulate_media(media="screen"); pg.set_viewport_size(size); pg.evaluate(R % json.dumps(run_doc()))
            assert not wide and "[object Object]" not in text and "abab" in text, (wide, text[:300])
        step("long names stay inside a printed page and the modules of the engine are written out", paper_fit)
        def forced():
            # Windows contrast themes leave the colours of an SVG alone: the report gives it the colours of the system
            pg.emulate_media(forced_colors="active", color_scheme="dark")
            lum = pg.evaluate("[...document.querySelectorAll('.rf .tx')].map(e => getComputedStyle(e).fill.match(/\\d+/g).slice(0, 3).reduce((a, b) => a + +b, 0))")
            pg.emulate_media(forced_colors="none", color_scheme="light"); assert lum and min(lum) > 600, lum[:4]
        step("a contrast theme with a black page writes the step names in white", forced)
        AXE = axe_path()
        def axe():
            pg.add_script_tag(path=AXE)
            v = pg.evaluate("axe.run('#m', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.map(v => [v.id, v.impact, v.nodes.length]))")
            assert not v, v
        if AXE: step("axe-core: no violation", axe)
        else: print("SKIP axe-core not available")
        def small():
            r = pg.evaluate("[...document.querySelectorAll('.rf button, .rf label')].map(e => e.getBoundingClientRect()).filter(r => r.width < 24 || r.height < 24).length"); assert r == 0, r
        step("WCAG 2.5.8: buttons and labels at least 24 x 24 px", small)
        def speed():
            big = run_doc(50, 100, 5000); t0 = time.time()
            pg.evaluate(R % json.dumps(big)); ms = pg.evaluate("performance.now()") and (time.time() - t0) * 1000
            assert ms < 3000, ms
            print(f"MISURA rapporto_flow: 50 steps x 100 parameters (5000), 5000 parameter rows -> {ms:.0f} ms")
        step("render in under 3 s with 5000 features", speed)
        b.close()
    assert not errs, errs
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
