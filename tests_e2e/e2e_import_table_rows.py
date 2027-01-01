"""«Import CSV/TSV» over the sample table: the cells of the table show the role, time and concentration of the open files, after one import, a second one with
the table open, an undo and «Back». Synthetic files."""
# covers: mzlab/web/samples-io.js, mzlab/web/open-now.js, mzlab/web/columns-samples.js
import sys, os, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
lib.AUTO_TIMES = False
from lib import *
import synth
step = steps = Steps()
NAMES = ["T_t000min", "T_t030min", "T_t060min"]
tmp = Path(tempfile.mkdtemp(prefix="rows_"))
paths = []
for k, n in enumerate(NAMES):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, seed=k); paths.append(str(p))
HEAD = "filename,role,time_min,concentration,concentration_unit\n"
FIRST = HEAD + "T_t000min.mzML,qc,,,\nT_t030min.mzML,blank,25,,\nT_t060min.mzML,standard,,5,mg/L\n"
SECOND = HEAD + "T_t000min.mzML,sample,12,,\nT_t030min.mzML,sample,40,,\nT_t060min.mzML,standard,,NA,\n"
# per file: role, time, whether the time can be written, concentration (None: no cell)
CELLS = """() => Object.fromEntries([...document.querySelectorAll('#flist tbody tr')].filter(tr => tr.querySelector('select[data-k=type]')).map(tr => {
  const f = ST.files[+tr.querySelector('select[data-k=type]').dataset.i], time = tr.querySelector('input[data-k=time]'), conc = tr.querySelector('input[data-k=conc]');
  return [f.name, [tr.querySelector('select[data-k=type]').value, time ? time.value : null, time ? !time.disabled : false, conc ? conc.value : null]];
}))"""
# after the first one no row has a time, so the table has no time column (a blank keeps its time in the exported table)
AFTER_FIRST = {"T_t000min.mzML": ["qc", None, False, None], "T_t030min.mzML": ["blank", None, False, ""], "T_t060min.mzML": ["standard", None, False, "5"]}
AFTER_SECOND = {"T_t000min.mzML": ["sample", "12", True, None], "T_t030min.mzML": ["sample", "40", True, None], "T_t060min.mzML": ["standard", "", False, ""]}
r = Run(port=9862, wd="/tmp/wd_rows")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.length >= 3 && ST.files.every(f => f.prop)", timeout=30000)
        lib.show_table(pg)
        preview = pg.locator("#cmp-preview")
        def load(text):
            # the button of the table keeps the focus inside it, where the repaint of the file list leaves the table alone
            with pg.expect_file_chooser() as chooser:
                pg.click("#sample-import")
            chooser.value.set_files({"name": "t.csv", "mimeType": "text/csv", "buffer": text.encode()})
            preview.wait_for(timeout=30000)
            preview.get_by_role("button", name="Apply metadata").click()
            preview.wait_for(state="detached")
            pg.wait_for_function("() => document.activeElement?.id === 'sample-import'", timeout=15000)
        def shows(want):
            got = pg.evaluate(CELLS)
            assert got == want, got
        def first():
            load(FIRST); shows(AFTER_FIRST)
        step("after an import the table shows the new roles, times and concentration", first)
        def second():
            load(SECOND); shows(AFTER_SECOND)
        step("a second import with the table open shows its values", second)
        def undo():
            pg.keyboard.press("Control+z")
            pg.wait_for_function("() => SAMPLES.files().some(f => SAMPLES.kindOf(f) === 'qc')", timeout=15000)
            shows(AFTER_FIRST)
        step("undo puts the table back", undo)
        def again():
            pg.keyboard.press("Control+Shift+z")
            pg.wait_for_function("() => SAMPLES.files().every(f => SAMPLES.kindOf(f) !== 'qc')", timeout=15000)
            pg.click("#backwork")
            lib.show_table(pg); shows(AFTER_SECOND)
        step("redo, «Back» and the table again: the same values", again)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
