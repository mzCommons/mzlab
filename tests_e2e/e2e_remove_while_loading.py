"""× on the row of a file that is still loading: the row goes at once (also while the file is being read), the others go on, the file does not come back when its read ends all the
same, and it can be given again. A row cancelled while others load does not stay as «Cancelled». The uploads are held back by a wrapper of fetch. Synthetic data."""
# covers: mzlab/web/shell.js, mzlab/web/upload-rows.js, mzlab/web/upload-helpers.js, mzlab/web/conversione.js
import sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import synth
step = steps = Steps()
FILES = synth.make_series(tempfile.mkdtemp(prefix="remove_"), [0, 5, 15], False, False)
A, B, C = [os.path.basename(f) for f in FILES]
ROWS = "[...document.querySelectorAll('#fl-up [data-up]')].map(e => e.dataset.up)"
OPEN = "E.files.filter(f => !f.gone).map(f => f.file).sort()"
r = Run(port=8933, wd="/tmp/wdremove")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_selector("#drop")
        pg.evaluate("""(() => { window.__free = {}; const f = window.fetch;
          window.fetch = function (u, o) { if (typeof u !== 'string' || !u.startsWith('api/upload?')) return f.call(this, u, o);
            return new Promise(ok => { window.__free[decodeURIComponent(u.split('name=')[1])] = ok; }).then(() => f.call(this, u, o)); }; })()""")       # sendFile (shell.js) on the outermost fetch
        pg.set_input_files("#pick", FILES)
        wait_for_js(pg, "Object.keys(window.__free).length === 3 && document.querySelectorAll('#fl-up [data-up]').length === 3", 60000)

        def gone_at_once():
            pg.click(f"#flst [data-up-x='{B}']")
            wait_for_js(pg, f"!{ROWS}.includes('{B}')", 2000)      # its read has not ended yet
            assert pg.evaluate(ROWS) == [A, C]
        step("× on a file being read takes its row out at once", gone_at_once)

        def no_cancelled_row():
            pg.evaluate("CONVROWS.add('other.mzML', 'wait'); ")
            wait_for_js(pg, f"{ROWS}.includes('other.mzML')", 2000)
            pg.evaluate("CONVROWS.finish('other.mzML', 'cancel')")
            wait_for_js(pg, f"!{ROWS}.includes('other.mzML')", 2000)
            pg.evaluate("CONVROWS.drop('other.mzML')")
        step("a row cancelled while others load does not stay as «Cancelled»", no_cancelled_row)

        def does_not_come_back():
            for n in (B, A, C): pg.evaluate("n => window.__free[n]()", n)      # B's read ends all the same
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0", 90000)
            assert pg.evaluate(OPEN) == sorted([A, C])
            assert sorted(pg.evaluate("ST.files.map(f => f.name)")) == sorted([A, C])
            wait_for_js(pg, f"{ROWS}.length === 0", 10000)
        step("the removed file does not come back when its read ends, the others open", does_not_come_back)

        def again():
            pg.evaluate("delete window.__free[%r]" % B)
            pg.set_input_files("#pick", [FILES[1]])
            wait_for_js(pg, f"!!window.__free['{B}']", 30000)
            pg.evaluate("n => window.__free[n]()", B)
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0", 90000)
            assert pg.evaluate(OPEN) == sorted([A, B, C])
        step("given again, it loads", again)
        def keyboard_cancel():
            batch = synth.make_series(tempfile.mkdtemp(prefix="keyboard_"), [20, 25, 30], False, False)
            names = [os.path.basename(path) for path in batch]
            pg.evaluate("window.__free = {}")
            pg.set_input_files("#pick", batch)
            wait_for_js(pg, "Object.keys(window.__free).length === 3", 60000)
            def cancel_button(name):
                return pg.locator(f"#fl-up [data-up-x='{name}']")
            first, middle, last = map(cancel_button, names)
            middle.press("Enter")
            for target, key in [(last, "Space"), (first, "Enter")]:
                target.wait_for()
                assert target.evaluate("b => document.activeElement === b"), pg.evaluate(ROWS)
                pg.keyboard.press(key)
            wait_for_js(pg, f"{ROWS}.length === 0", 2000)
            assert pg.evaluate("document.activeElement.id === 'addf'")
            pg.evaluate("Object.values(window.__free).forEach(release => release())")
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0", 90000)
            assert pg.evaluate(OPEN) == sorted([A, B, C])
        step("keyboard cancellation focuses the next file, previous file and finally Load more files", keyboard_cancel)
        r.b.close()
finally:
    r.srv.terminate()
for s_ in steps: print("  ", s_)
sys.exit(1 if [s_ for s_ in steps if s_[1] != "ok"] else 0)
