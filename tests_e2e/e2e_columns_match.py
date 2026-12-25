"""«Apply to matching» in the sample table: after a value is typed in a column cell, files whose names have the same shape (digits ignored) and an empty cell in that column are offered
the same value in one quiet line; «Fill n» writes only empty cells and marks them, «Undo» takes it back, «Not now» is remembered for that column and shape, a name of its own shape is never
offered. Synthetic files with invented names."""
# covers: mzlab/web/columns-match.js, mzlab/web/columns-samples.js, mzlab/web/app-dialogs.css
import sys, os, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
lib.AUTO_TIMES = False
from lib import *
import synth
step = steps = Steps()
NAMES = ["QC_01", "QC_02", "QC_03", "QC_04", "Blank_01"]
tmp = Path(tempfile.mkdtemp(prefix="cm_"))
paths = []
for k, n in enumerate(NAMES):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, seed=k); paths.append(str(p))
cell = lambda pg, name: pg.locator(f"#flist tr:has(:text-is('{name}')) input[data-xk=batch]")
def type_in(pg, name, v):
    c = cell(pg, name); c.fill(v); c.dispatch_event("change")
r = Run(port=8830 + 161, wd="/tmp/wd_colonne_match")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.length >= 5 && ST.files.every(f => f.prop)", timeout=30000)
        lib.show_table(pg)
        pg.wait_for_selector("#colsbtn", timeout=15000)
        pg.click("#colsbtn"); pg.wait_for_selector("#colsdlg[open]"); pg.check("#colsdlg [data-cc=batch]"); pg.click("#colsclose")
        pg.wait_for_selector("#flist input[data-xk=batch]")
        def offered():
            type_in(pg, "QC_01", "B7")
            pg.wait_for_selector("#colsmatch [data-cmfill]", timeout=15000)
            txt = pg.inner_text("#colsmatch")
            assert "B7" in txt and "3 more files" in txt and "QC_01" in txt, txt
            assert cell(pg, "QC_02").input_value() == "", "nothing is written before the click"
        step("a typed value is offered to the files whose names have the same shape", offered)
        def filled():
            pg.click("[data-cmfill]")
            pg.wait_for_function("document.querySelector('#colsmatch') && document.querySelector('#colsmatch').textContent.includes('3 cells filled')", timeout=15000)
            assert [cell(pg, n).input_value() for n in ("QC_02", "QC_03", "QC_04")] == ["B7"] * 3
            assert cell(pg, "Blank_01").input_value() == "", "a name of another shape is left alone"
            assert "guess" in (cell(pg, "QC_03").get_attribute("class") or ""), "a filled cell is marked"
        step("«Fill» writes the empty cells of the matching files and marks them", filled)
        def undone():
            pg.click("[data-cmundo]")
            pg.wait_for_function("!document.querySelector('[data-cmundo]')", timeout=15000)
            assert [cell(pg, n).input_value() for n in ("QC_02", "QC_03", "QC_04")] == [""] * 3
            assert cell(pg, "QC_01").input_value() == "B7", "the typed value stays"
        step("«Undo» takes the fill back and keeps the typed value", undone)
        def not_now():
            type_in(pg, "QC_02", "B8")
            pg.wait_for_selector("#colsmatch [data-cmno]", timeout=15000)
            assert "2 more files" in pg.inner_text("#colsmatch"), "only the empty cells count"
            pg.click("[data-cmno]")
            assert pg.locator("#colsmatch").count() == 0
            assert pg.evaluate("NB.sampleCols.dis.includes('m:batch:QC_#')")
            type_in(pg, "QC_03", "B9")
            wait_for_js(pg, "NB.sampleEx['QC_03.mzML'] && NB.sampleEx['QC_03.mzML'].batch === 'B9'")
            assert pg.locator("#colsmatch").count() == 0, "«Not now» is remembered for that column and shape"
        step("«Not now» is remembered for that column and shape", not_now)
        def alone():
            type_in(pg, "Blank_01", "B1")
            wait_for_js(pg, "NB.sampleEx['Blank_01.mzML'] && NB.sampleEx['Blank_01.mzML'].batch === 'B1'")
            assert pg.locator("#colsmatch").count() == 0, "a name with no sibling of its shape is never offered"
        step("a name with no sibling of its shape gets no offer", alone)
        def shots():
            pg.evaluate("NB.sampleCols = { ...NB.sampleCols, dis: [] }")
            for n in ("QC_02", "QC_03"): type_in(pg, n, "")
            wait_for_js(pg, "!(NB.sampleEx['QC_02.mzML'] || {}).batch && !(NB.sampleEx['QC_03.mzML'] || {}).batch")
            type_in(pg, "QC_04", "B7")
            pg.wait_for_selector("#colsmatch [data-cmfill]", timeout=15000)
            n = pg.evaluate("[...document.querySelectorAll('#colsmatch button')].filter(b => { const r = b.getBoundingClientRect(); return r.height < 24 || r.width < 24; }).length")
            assert n == 0, "buttons are at least 24 px"
            os.makedirs("/tmp/shots", exist_ok=True)
            for tag, w, h in (("desktop", 1280, 800), ("tablet-land", 1180, 820), ("tablet-port", 820, 1180)):
                pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"document.documentElement.clientWidth === {w}")
                assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth + 1"), tag
                pg.screenshot(path=f"/tmp/shots/match-{tag}.png")
        step("the line fits desktop and tablet, buttons are at least 24 px", shots)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
