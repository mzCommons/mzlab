"""Extra columns of the loading table: a preset column and a custom one are added from the «Columns» dialog, values are typed in the cells, a reload keeps the definitions and the values,
and the TSV of the sample table (the export of the Statistics panel) carries the columns. Synthetic files."""
# covers: mzlab/web/app.css, mzlab/web/samples-panel.js, mzlab/web/columns-samples.js
import sys, os, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
lib.AUTO_TIMES = False
from lib import *
import synth
step = steps = Steps()

def table_of(pg):
    """The sample table as the page exports it: the header and the rows by file name."""
    text = pg.evaluate("loadScript('samples-io.js').then(() => SAMPLE_IO.text(SAMPLES.files()))")
    lines = [l.split("\t") for l in text.split("\n") if l and not l.startswith("#")]
    return lines[0], {r[0]: dict(zip(lines[0], r)) for r in lines[1:]}
NAMES = ["X_t000min", "X_t005min"]
tmp = Path(tempfile.mkdtemp(prefix="cols_"))
paths = []
for k, n in enumerate(NAMES):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, seed=k); paths.append(str(p))
r = Run(port=8830 + 150, wd="/tmp/wd_colonne")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.length >= 2 && ST.files.every(f => f.prop)", timeout=30000)
        lib.show_table(pg)
        pg.wait_for_selector("#colsbtn", timeout=15000)
        def return_focus():
            for opener in ("#colsbtn", "#colsplus"):
                pg.focus(opener)
                pg.keyboard.press("Enter")
                pg.wait_for_selector("#colsdlg[open]")
                pg.keyboard.press("Escape")
                pg.wait_for_selector("#colsdlg", state="detached")
                assert pg.evaluate("document.activeElement.id") == opener[1:], opener
        step("Escape returns to the Columns or Add column button that opened the dialog", return_focus)
        def add():
            pg.click("#colsbtn"); pg.wait_for_selector("#colsdlg[open]")
            pg.check("#colsdlg [data-cc=dil]")
            pg.fill("#colsnew", "Pump"); pg.select_option("#colstype", "number"); pg.fill("#colsunit", "bar"); pg.click("#colsadd")
            preset = pg.locator("#colsdlg [data-cc=dil]")
            up, down = pg.locator("#colsdlg [data-cup]"), pg.locator("#colsdlg [data-cdown]")
            assert up.is_enabled() and down.is_disabled()
            preset.press("Space")
            assert up.is_disabled() and down.is_disabled()
            preset.press("Space")
            assert up.is_disabled() and down.is_enabled()
            assert preset.evaluate("el => el === document.activeElement")
            down.press("Enter")
            assert up.is_enabled() and down.is_disabled()
            pg.click("#colsclose")
            pg.wait_for_selector("#colsdlg", state="detached")
            assert pg.evaluate("document.activeElement.id") == "colsbtn", "toolbar focus after table redraw"
            heads = pg.eval_on_selector_all("#flist thead th", "e => e.map(x => x.textContent.replace(/×$/, '').trim())")
            dil = pg.evaluate("I18N.t('load.cols.p.dil')")
            assert dil in heads and "Pump (bar)" in heads, heads
        step("a preset and a custom column are added", add)
        def fill():
            sel = "#flist tr:has(:text-is('X_t000min')) input[data-xf]"
            inputs = pg.query_selector_all(sel); assert len(inputs) == 2
            inputs[0].fill("10"); inputs[0].dispatch_event("change")
            inputs[1].fill("abc"); inputs[1].dispatch_event("change")
            assert inputs[1].get_attribute("aria-invalid") == "true", "a text in a number column is flagged"
            alert = pg.locator(sel).nth(1).locator("..").get_by_role("alert")
            assert alert.is_visible() and alert.inner_text() == pg.evaluate("I18N.t('load.cols.bad')")
            assert inputs[1].get_attribute("aria-describedby") == alert.get_attribute("id")
            inputs[1].dispatch_event("change")
            assert alert.count() == 1
            inputs[1].fill("2,5"); inputs[1].dispatch_event("change")
            assert alert.count() == 0
            assert not inputs[1].get_attribute("aria-describedby") and not inputs[1].get_attribute("aria-invalid")
            assert pg.evaluate("Object.values(NB.sampleEx['X_t000min.mzML']).join('|')") == "10|2.5"
        step("values are typed and checked", fill)
        def export():
            head, rows = table_of(pg)
            assert "dilution" in head and "Pump (bar)" in head, head
            assert (rows["X_t000min.mzML"]["dilution"], rows["X_t000min.mzML"]["Pump (bar)"]) == ("10", "2.5"), rows
        step("the TSV carries the columns", export)
        def imported():
            csv = tmp / "meta.csv"; csv.write_text("filename,sample_type,time\nX_t000min.mzML,Blank,\nX_t005min.mzML,Sample,5\nother.mzML,Sample,9\n", encoding="utf-8")
            kinds = "SAMPLES.files().map(f => SAMPLES.kindOf(f)).join()"
            before = pg.evaluate(kinds)
            assert pg.locator("#sample-import").is_visible()
            pg.set_input_files("#sample-import-file", str(csv)); pg.wait_for_selector("#cmp-preview[open]")
            assert pg.evaluate("I18N.t('meta.unmatched')") in pg.inner_text("#cmp-preview")
            pg.keyboard.press("Escape"); pg.wait_for_selector("#cmp-preview", state="detached")
            assert pg.evaluate(kinds) == before, "cancel changes nothing"
            pg.set_input_files("#sample-import-file", str(csv)); pg.click("#cmp-preview button:not([autofocus])")
            pg.wait_for_function("() => SAMPLES.files().some(f => SAMPLES.kindOf(f) === 'blank')")
        step("Import CSV/TSV over the table: preview, cancel, apply", imported)
        def reload():
            pg.evaluate("nbSave()"); pg.reload(); pg.wait_for_function("typeof NB !== 'undefined' && NB.sampleCols && NB.sampleCols.on.length === 2", timeout=30000)
            assert pg.evaluate("JSON.stringify(NB.sampleCols.on.length)") == "2"
            assert pg.evaluate("NB.sampleEx['X_t000min.mzML'] && Object.keys(NB.sampleEx['X_t000min.mzML']).length") == 2
        step("a reload keeps the definitions and the values", reload)
        def hide():
            lib.show_table(pg); pg.wait_for_selector("[data-colhide]", timeout=15000)
            pg.add_style_tag(content=".ldtab th{font-size:26px!important;letter-spacing:2px}")      # wide headers (other fonts): the × must stay in its own cell, not under the next one
            btn = pg.locator("#flist thead th:has-text('Pump') [data-colhide]")      # a locator: the table repaints, a handle would go stale
            assert "Pump" in (btn.get_attribute("aria-label") or ""), "the × of the Pump header has a named label"
            btn.click()
            assert pg.evaluate("NB.sampleCols.on.length") == 1 and pg.evaluate("NB.sampleCols.custom.length") == 1, "hidden from the view, the definition stays"
            assert pg.evaluate("Object.keys(NB.sampleEx['X_t000min.mzML']).length") == 2, "the values stay"
            assert not pg.query_selector("th:has-text('Pump')"), "the column is gone from the table"
            assert pg.evaluate("document.activeElement && document.activeElement.id") == "colsplus", "the focus moves to +"
            pg.click("#colsplus"); pg.wait_for_selector("#colsdlg[open]")
            pg.check("#colsdlg li [data-cc]")
            pg.click("#colsclose")
            assert pg.query_selector("th:has-text('Pump')"), "+ shows it again"
            assert pg.evaluate("Object.keys(NB.sampleEx['X_t000min.mzML']).length") == 2, "its values come back"
        step("× hides a column from the view and + brings it back with its values", hide)
        def touch_roles():
            # Open the table in landscape, then turn the tablet to portrait.
            q = r.b.new_page(viewport={"width": 1024, "height": 768}, has_touch=True, is_mobile=True, reduced_motion="reduce")
            q.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
            q.add_init_script("sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}))")
            q.goto(f"http://127.0.0.1:{r.port}/")
            q.wait_for_function("typeof QA11Y !== 'undefined' && !!document.querySelector('#drop').onclick")
            q.evaluate("UIP.theme='dark';uipApply();QA11Y.write({bg:'hc'})")
            stage(q, paths); open_first(q); ready(q)
            q.click("#addf"); q.wait_for_selector("#wtable")
            q.set_viewport_size({"width": 768, "height": 1024})
            table = q.locator("#flist .ldwrap")
            table.scroll_into_view_if_needed()
            # Check only the resting positions. Other columns can scroll out of view.
            for end, selector in ((False, "select[data-k=type]"), (True, "button[data-mv]")):
                table.evaluate("(el, end) => el.scrollLeft = end ? el.scrollWidth : 0", end)
                frames(q, 3)
                target = table.locator(selector).first
                hit = target.evaluate("""el => {
                    const b = el.getBoundingClientRect();
                    const x = el.tagName === 'SELECT' ? b.right - 12 : b.left + b.width / 2;
                    const top = document.elementFromPoint(x, b.top + b.height / 2);
                    return [el.contains(top), top?.getAttribute('aria-label')];
                }""")
                assert hit[0], (selector, "touch intercepted", hit[1])
            q.close()
        step("tablet: Role arrow and Move to group accept touch at opposite ends of the table", touch_roles)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
