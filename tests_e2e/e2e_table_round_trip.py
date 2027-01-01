"""The sample table as a file: a missing value, a new column, a replicate label and a blank with a time are imported with preview, exported, read back with
nothing changed, undone in one step, and kept by a saved workflow. Synthetic files."""
# covers: mzlab/web/samples-io.js, mzlab/web/samples-panel.js, mzlab/web/samples-table.js, mzlab/web/columns-samples.js, mzlab/web/workflow-files.js
import sys, os, json, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
lib.AUTO_TIMES = False
from lib import *
import synth
step = steps = Steps()
NAMES = ["T_t000min", "T_t030min", "Blank_1"]
tmp = Path(tempfile.mkdtemp(prefix="table_"))
paths = []
for k, n in enumerate(NAMES):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, seed=k); paths.append(str(p))
TABLE = ("filename;sample_type;time;time_unit;concentration;concentration_unit;replicate_group;Lamp power (W)\n"
         "T_t000min.mzML;;0;min;NA;;A;15,5\n"
         "T_t030min.mzML;;30;min;2;mg/L;B;\n"
         "Blank_1.mzML;solvent;30;min;;;;\n")
STATE = "SAMPLES.files().map(f => [f.file, f.time ?? null, f.conc ?? null, f.rep ?? null, f.cx?.missing?.concentration ?? null])"
r = Run(port=9861, wd="/tmp/wd_table")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.length >= 3 && ST.files.every(f => f.prop)", timeout=30000)
        lib.show_table(pg)
        preview = pg.locator("#cmp-preview")
        confirm = preview.get_by_role("button", name="Apply metadata")
        export = "loadScript('samples-io.js').then(() => SAMPLE_IO.text(SAMPLES.files()))"
        def review(text, name="t.csv"):
            pg.set_input_files("#sample-import-file", {"name": name, "mimeType": "text/csv", "buffer": text.encode()})
            preview.wait_for(timeout=30000)
        before = {}
        def imported():
            before.update(state=pg.evaluate(STATE))
            review(TABLE)
            assert "Lamp power" in preview.inner_text() and preview.get_by_role("checkbox").is_checked()
            assert preview.evaluate("d => d.matches(':modal') && d.contains(document.activeElement)")
            confirm.click(); preview.wait_for(state="detached")
            pg.wait_for_function("() => SAMPLES.files().some(f => f.rep === 'A')", timeout=15000)
            got = {f[0]: f[1:] for f in pg.evaluate(STATE)}
            assert got["T_t000min.mzML"] == [0, None, "A", "NA"], got
            assert got["T_t030min.mzML"] == [30, 2, "B", None], got
            assert got["Blank_1.mzML"][0] == 30, got
            assert any("Lamp power" in h for h in pg.locator("#flist thead th").all_inner_texts()), "the new column is in the table"
        step("a table is imported after the preview: missing value, replicate label, new column, blank with a time", imported)
        def again():
            text = pg.evaluate(export)
            rows = {l.split("\t")[0]: l.split("\t") for l in text.splitlines() if not l.startswith("#")}
            head = rows["filename"]
            at = lambda file, column: rows[file][head.index(column)]
            assert at("T_t000min.mzML", "concentration") == "NA" and at("T_t000min.mzML", "Lamp power (W)") == "15,5", text
            assert at("Blank_1.mzML", "blank_kind") == "solvent", text
            assert at("Blank_1.mzML", "time") == "30" and at("T_t030min.mzML", "replicate_group") == "B", text
            before.update(text=text)
            review(text, "t.tsv")
            assert confirm.is_disabled(), preview.inner_text()
            pg.keyboard.press("Escape"); preview.wait_for(state="detached")
        step("the exported table holds them, and reading it back changes nothing", again)
        def saved():
            with pg.expect_download(timeout=60000) as got:
                pg.evaluate("WORKFLOW.export()")
            wf = json.loads(Path(got.value.path()).read_text())
            op = [o for o in wf["operations"] if o["op"] == "samples"][-1]
            assert [c["name"] for c in op["columns"]].count("Lamp power (W)") == 1, op
            pg.evaluate("""() => { NB.sampleEx = {}; SAMPLES.apply(SAMPLES.files().map(f => ({ file: f.file, time: null, conc: null, cunit: null, rep: '', cx: {} }))); renderFiles(); }""")
            assert pg.evaluate(export) != before["text"]
            pg.evaluate("wf => WORKFLOW.applyWorkflow(wf)", wf)
            pg.wait_for_function("() => window.WORKFLOW && !document.querySelector('.busy')", timeout=30000)
            assert pg.locator("#askdlg[open]").count() == 0, pg.locator("#askdlg").inner_text()      # our own file opens without a warning
            assert pg.evaluate(export) == before["text"], pg.evaluate(export)
        step("a saved workflow gives the same table back", saved)
        def undo():
            review("filename;concentration\nT_t030min.mzML;n.d.\n")
            confirm.click(); preview.wait_for(state="detached")
            pg.wait_for_function("() => SAMPLES.files().find(f => f.file === 'T_t030min.mzML').conc == null", timeout=15000)
            pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("Control+z")
            pg.wait_for_function("() => SAMPLES.files().find(f => f.file === 'T_t030min.mzML').conc === 2", timeout=15000)
            assert pg.evaluate(export) == before["text"], pg.evaluate(export)
        step("one undo takes an import back", undo)
        def imported_order():
            review("filename,injection_order\nT_t000min.mzML,22\n")
            confirm.click(); preview.wait_for(state="detached")
            cell = pg.locator('#flist td[data-ord="T_t000min.mzML"]')
            assert cell.inner_text() == "22", cell.inner_text()
            text = pg.evaluate(export)
            rows = [line.split("\t") for line in text.splitlines() if not line.startswith("#")]
            assert next(r for r in rows if r[0] == "T_t000min.mzML")[rows[0].index("injection_order")] == "22"
            review(text, "t.tsv")
            assert confirm.is_disabled(), preview.inner_text()
            pg.keyboard.press("Escape"); preview.wait_for(state="detached")
            pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("Control+z")
            pg.wait_for_function("() => document.querySelector('#flist td[data-ord=\"T_t000min.mzML\"]')?.textContent !== '22'")
            assert pg.evaluate(export) == before["text"], pg.evaluate(export)
        step("an accepted injection order survives export and reimport until undo", imported_order)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
