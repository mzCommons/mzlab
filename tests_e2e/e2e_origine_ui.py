"""Original location and acquisition time in the file info tab and the Method window head (ORIGIN-UI): the path is cut in the middle on one line, the tooltip and the
copy button give the full text, a file without values shows no row. Made-up origin on a synthetic Orbitrap file; desktop 1280 and 1440, tablet landscape and portrait."""
# covers: mzlab/web/metodo-doc.js, mzlab/web/banco-file.js, mzlab/web/banco.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
LONG = "D:\\Studies\\Project_Example\\Batch_2026_01\\Samples\\Replicate_A\\sample_001.raw"
ORIGIN = {"acquired": "2026-01-02T03:04:05", "source_path": LONG}
INFO = {"file": "x.mzML", "start": "2026-01-02T03:04:05Z", "rt": [1, 2], "mz_range": {}, "scans": 1, "levels": {}, "instrument": "Orbitrap", "filters": []}
D = synth("origine_ui")
r = Run(port=8993, wd="/tmp/wd_origine_ui")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        for name, w, h in (("desktop 1280", 1280, 800), ("desktop 1440", 1440, 900), ("tablet landscape", 1024, 768), ("tablet portrait", 768, 1024)):
            def case(w=w, h=h):
                pg.set_viewport_size({"width": w, "height": h})
                pg.evaluate("""async ([i, o]) => { await Promise.all([loadScript('m:banco-file.js'), loadScript('m:metodo-origine.js')]); let d = document.getElementById('t-origin'); if (!d) { d = document.createElement('div'); d.id = 't-origin'; d.className = 'hri-body'; d.style.cssText = 'position:fixed;top:60px;left:10px;width:300px;background:#fff;z-index:99999'; document.body.appendChild(d); } d.innerHTML = BFIL.fileHtml(i, o); }""", [INFO, ORIGIN])
                sp = pg.locator("#t-origin .mo-path")
                assert sp.count() == 1, "one path"
                assert "…" in sp.inner_text() and sp.get_attribute("title") == LONG, (sp.inner_text(), sp.get_attribute("title"))
                assert pg.evaluate("(() => { const e = document.querySelector('#t-origin .mo-path'); return e.getBoundingClientRect().height < 40; })()"), "path on at most two lines"
                assert pg.evaluate("document.getElementById('t-origin').scrollWidth <= document.getElementById('t-origin').clientWidth + 1"), "no horizontal overflow"
                pg.focus("#t-origin .mo-path"); assert pg.evaluate("document.activeElement.classList.contains('mo-path')"), "the path takes keyboard focus"
                assert pg.evaluate("document.querySelector('#t-origin [data-mcopy]').getBoundingClientRect().height >= 20"), "copy button is big enough"
            step(f"info tab, long path cut with tooltip ({name})", case)
        def copy():
            pg.evaluate("() => { window.clipboardCopy = async p => { window.__copied = p['text/plain']; }; }")
            pg.click("#t-origin [data-mcopy]"); pg.wait_for_function("window.__copied !== undefined")
            assert pg.evaluate("window.__copied") == LONG
        step("the copy button puts the full path on the clipboard", copy)
        def none():
            pg.evaluate("async ([i]) => { document.getElementById('t-origin').innerHTML = BFIL.fileHtml(i, {}); }", [INFO])
            assert pg.locator("#t-origin .mo-path").count() == 0 and "Original location" not in pg.inner_text("#t-origin")
        step("a file without the value shows no row", none)
        def head():
            h = pg.evaluate("async ([o]) => { await loadScript('m:metodo-origine.js'); return METODO_ORIGIN.items(o).map(x => x[0]); }", [ORIGIN]); assert h == ["Acquired", "Original location"], h
            assert pg.evaluate("() => METODO_ORIGIN.items({}).length") == 0
            assert pg.evaluate("() => METODO_ORIGIN.items({acquired: '2026-01-02T03:04:05'})[0][1]") == "2026-01-02 03:04:05"
        step("Method window rows: acquired and original location, none for an empty origin", head)
        assert not [e for e in r.errs if e[0] != "console.warning"], r.errs[:5]
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(("  ok  " if s == "ok" else " FAIL ") + n + ("" if s == "ok" else "  → " + s))
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
