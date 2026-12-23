"""«From file names» in the Columns dialog of the loading table: the fold asks the `name_preview` op (lazy .wasm `search`), offers the fields the file names carry as columns with
their coverage and examples (the span marked), writes nothing before «Add column», fills only EMPTY cells (a typed value stays), marks the cells it filled until they are edited,
hides an offer with «Not now» and brings it back, and one «Undo» takes the last add back. Synthetic files with invented names."""
# covers: mzlab/web/columns-names.js, mzlab/web/columns-samples.js, mzlab/web/app-dialogs.css
import sys, os, re, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
lib.AUTO_TIMES = False
from lib import *
import synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_columns_names.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
# two series of two timed files (one replicate written as (2) in the first), four standards with a concentration, a plate and a well
NAMES = ["X_t000min", "X_t005min(2)", "Y_t000min", "Y_t005min", "Std_0.5ppm_Plate1_A01", "Std_1ppm_Plate1_A02", "Std_2ppm_Plate1_A03", "Std_5ppm_Plate1_A04"]
tmp = Path(tempfile.mkdtemp(prefix="cn_"))
paths = []
for k, n in enumerate(NAMES):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, seed=k); paths.append(str(p))
cell = lambda pg, name, col: pg.locator(f"#flist tr:has(:text-is('{name}')) input[data-xk={col}]")
val = lambda pg, name, col: cell(pg, name, col).input_value()
r = Run(port=8830 + 160, wd="/tmp/wd_colonne_nomi")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.length >= 8 && ST.files.every(f => f.prop)", timeout=30000)
        lib.show_table(pg)
        pg.wait_for_selector("#colsbtn", timeout=15000)
        def offer():
            pg.click("#colsbtn"); pg.wait_for_selector("#colsdlg[open]")
            assert pg.locator("#colsnames-body").inner_text() == "", "the fold is closed until it is opened"
            pg.click("#colsnames summary")
            pg.wait_for_selector("#colsnames-body .colsname", timeout=30000)
            rows = pg.locator("#colsnames-body .colsname")
            txt = [rows.nth(i).inner_text() for i in range(rows.count())]
            assert len(txt) == 5, txt
            ser, conc, plate, well, rep = [rows.nth(i) for i in range(5)]        # the offers a column can take first, then the field too rare for a column
            assert "Series" in txt[0] and "4 of 8" in txt[0] and ser.locator("[data-cnadd]").count() == 1, txt[0]
            assert "Concentration (ppm)" in txt[1] and "4 of 8" in txt[1] and conc.locator("[data-cnadd]").count() == 1, txt[1]
            assert "Plate" in txt[2] and "4 of 8" in txt[2] and plate.locator("[data-cnadd]").count() == 1, txt[2]
            assert "Well" in txt[3] and "4 of 8" in txt[3] and well.locator("[data-cnadd]").count() == 1, txt[3]
            assert "Replicate" in txt[4] and "1 of 8" in txt[4] and rep.locator("[data-cnadd]").count() == 0, txt[4]
            marks = pg.evaluate("[...document.querySelectorAll('#colsnames-body mark')].map(m => m.textContent)")
            assert "X" in marks and any("ppm" in m for m in marks), marks
            assert pg.evaluate("!NB.sampleEx || Object.keys(NB.sampleEx).length === 0"), "asking writes nothing"
        step("the fold lists the fields with coverage and marked examples, and writes nothing", offer)
        def add_series():
            pg.click("[data-cnadd=series]")
            wait_for_js(pg, "Object.keys(NB.sampleEx || {}).length === 4")
            assert val(pg, "X_t000min", "n_series") == "X" and val(pg, "Y_t005min", "n_series") == "Y"
            assert cell(pg, "Std_1ppm_Plate1_A02", "n_series").input_value() == ""
            assert "guess" in (cell(pg, "X_t000min", "n_series").get_attribute("class") or ""), "a filled cell is marked"
            heads = pg.eval_on_selector_all("#flist thead th", "e => e.map(x => x.textContent.replace(/×$/, '').trim())")
            assert "Series" in heads, heads
        step("«Add column» fills the files that matched and marks the cells", add_series)
        def add_conc():
            pg.click("[data-cnadd=concentration]")
            wait_for_js(pg, "Object.values(NB.sampleEx).filter(v => v.n_conc !== undefined).length === 4")
            assert val(pg, "Std_0.5ppm_Plate1_A01", "n_conc") == "0.5" and val(pg, "Std_2ppm_Plate1_A03", "n_conc") == "2"
            heads = pg.eval_on_selector_all("#flist thead th", "e => e.map(x => x.textContent.replace(/×$/, '').trim())")
            assert "Concentration (ppm)" in heads, heads
        step("a concentration column takes the number and the unit", add_conc)
        def add_plate():
            pg.click("[data-cnadd=plate]"); wait_for_js(pg, "Object.values(NB.sampleEx).filter(v => v.n_plate !== undefined).length === 4")
            pg.click("[data-cnadd=well]"); wait_for_js(pg, "Object.values(NB.sampleEx).filter(v => v.n_well !== undefined).length === 4")
            assert val(pg, "Std_1ppm_Plate1_A02", "n_plate") == "1" and val(pg, "Std_1ppm_Plate1_A02", "n_well") == "A02"
            assert pg.locator("#flist tr:has(:text-is('X_t000min')) input[data-xk=n_well]").input_value() == ""
        step("a plate and a well column are filled from the names that say the word", add_plate)
        def typed_stays():
            pg.click("#colsclose")        # the dialog is modal: cells are edited with it closed
            c = cell(pg, "X_t000min", "n_series"); c.fill("mine"); c.dispatch_event("change")
            assert "guess" not in (cell(pg, "X_t000min", "n_series").get_attribute("class") or ""), "an edited cell is no longer marked"
            e = cell(pg, "Y_t005min", "n_series"); e.fill(""); e.dispatch_event("change")
            pg.click("#colsbtn"); pg.wait_for_selector("#colsdlg[open]")          # the fold is still open and asks again
            pg.wait_for_selector("#colsnames-body [data-cnadd=series]", timeout=15000)
            assert "Fill empty cells" in pg.inner_text("#colsnames-body [data-cnadd=series]")
            pg.click("[data-cnadd=series]")
            wait_for_js(pg, "NB.sampleEx['Y_t005min.mzML'] && NB.sampleEx['Y_t005min.mzML'].n_series === 'Y'")
            assert val(pg, "X_t000min", "n_series") == "mine", "a value typed by hand is never replaced"
        step("only empty cells are filled; a typed value stays", typed_stays)
        def undo():
            pg.click("[data-cnundo]")
            wait_for_js(pg, "!NB.sampleEx['Y_t005min.mzML'] || !NB.sampleEx['Y_t005min.mzML'].n_series")
            assert val(pg, "X_t000min", "n_series") == "mine" and val(pg, "Std_2ppm_Plate1_A03", "n_conc") == "2"
            assert pg.locator("[data-cnundo]").count() == 0
        step("Undo takes the last add back", undo)
        def dismiss():
            pg.click("[data-cndis=concentration]")
            assert pg.locator("#colsnames-body .colsname", has_text="Concentration").count() == 0
            assert pg.evaluate("NB.sampleCols.dis.includes('concentration')")
            pg.click("[data-cnrestore]")
            assert pg.locator("#colsnames-body .colsname", has_text="Concentration").count() == 1
            assert pg.evaluate("NB.sampleCols.dis.length === 0")
        step("«Not now» hides an offer and «Show» brings it back", dismiss)
        def pattern():
            inp = pg.locator("#cn-pat-in")
            inp.fill("Std_{concentration}{concentration_unit}_{sample_tray}_{well}"); inp.press("Enter")
            pg.wait_for_function("document.querySelector('#cn-pat-msg') && document.querySelector('#cn-pat-msg').textContent.includes('matches 4 of 8')", timeout=15000)
            assert "Not matched: X_t000min" in pg.inner_text("#cn-pat-msg"), pg.inner_text("#cn-pat-msg")
            assert pg.evaluate("NB.sampleCols.pat") == "Std_{concentration}{concentration_unit}_{sample_tray}_{well}"
            assert pg.evaluate("document.querySelector('#colsdlg').dataset.dirty") is None, "a saved pattern does not ask before closing"
            tray = pg.locator("#colsnames-body .colsname", has_text="Sample tray")
            assert tray.count() == 1 and "4 of 8" in tray.inner_text() and tray.locator(".cn-rule").count() == 1, tray.inner_text()
            assert pg.locator("#colsnames-body .colsname", has_text=re.compile(r"^\s*Plate")).locator(".cn-rule").count() == 0, "a suggestion is not tagged as the pattern"
            pg.click("[data-cnadd=sample_tray]")
            wait_for_js(pg, "Object.values(NB.sampleEx).filter(v => v.n_sample_tray !== undefined).length === 4")
            assert val(pg, "Std_1ppm_Plate1_A02", "n_sample_tray") == "Plate1" and val(pg, "X_t000min", "n_sample_tray") == ""
            assert "Sample tray" in pg.eval_on_selector_all("#flist thead th", "e => e.map(x => x.textContent.replace(/×$/, '').trim())")
        step("a name pattern is read, saved, tagged, and its own group becomes a column", pattern)
        def pattern_bad_and_clear():
            inp = pg.locator("#cn-pat-in"); inp.fill("{series}{series}"); inp.press("Enter")
            pg.wait_for_selector("#cn-pat-msg[role=alert]", timeout=15000)
            assert pg.locator("#colsnames-body .colsname").count() >= 3, "the suggestions stay when the pattern is bad"
            pg.locator("#cn-pat-in").fill("Std_{concentration}{concentration_unit}_{sample_tray}_{well}"); pg.locator("#cn-pat-in").press("Enter")
            pg.wait_for_function("document.querySelector('#cn-pat-msg') && document.querySelector('#cn-pat-msg').textContent.includes('matches 4 of 8')", timeout=15000)
            pg.click("[data-cnpatclear]")
            pg.wait_for_function("!document.querySelector('#cn-pat-msg') && !document.querySelector('[data-cnpatclear]')", timeout=15000)
            assert pg.evaluate("NB.sampleCols.pat") == "" and pg.locator("#colsnames-body .cn-rule").count() == 0
        step("a pattern that cannot be read says so; clearing it brings the suggestions back", pattern_bad_and_clear)
        def pattern_kept_and_shots():
            pg.locator("#cn-pat-in").fill("Std_{concentration}{concentration_unit}_{plate}_{well}"); pg.locator("#cn-pat-in").press("Enter")
            pg.wait_for_selector("#cn-pat-msg", timeout=15000)
            pg.click("#colsclose"); pg.click("#colsbtn"); pg.wait_for_selector("#colsdlg[open]")
            assert pg.locator("#cn-pat-in").input_value() == "Std_{concentration}{concentration_unit}_{plate}_{well}", "the pattern is kept with the project"
            os.makedirs("/tmp/shots", exist_ok=True)
            for tag, w, h in (("desktop", 1280, 800), ("tablet-land", 1180, 820), ("tablet-port", 820, 1180)):
                pg.set_viewport_size({"width": w, "height": h}); wait_for_js(pg, f"document.documentElement.clientWidth === {w}")
                assert pg.evaluate("(() => { const d = document.querySelector('#colsdlg'); return d.scrollWidth <= d.clientWidth + 1; })()"), tag
                pg.screenshot(path=f"/tmp/shots/pattern-{tag}.png")
            pg.set_viewport_size({"width": 1280, "height": 800})
        step("the pattern is kept with the project and the dialog fits desktop and tablet", pattern_kept_and_shots)
        def keyboard_size():
            n = pg.evaluate("[...document.querySelectorAll('#colsnames-body button')].filter(b => { const r = b.getBoundingClientRect(); return r.height < 24 || r.width < 24; }).length")
            assert n == 0, n
            over = pg.evaluate("(() => { const d = document.querySelector('#colsdlg'); return d.scrollWidth > d.clientWidth + 1; })()")
            assert not over, "no sideways scroll in the dialog"
        step("buttons are at least 24 px and the dialog does not scroll sideways", keyboard_size)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
