"""Load table: a redraw that arrives while a field is being typed in waits, so the text reaches the file of its own row."""
# covers: mzlab/web/campi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from synth import write_full
from pathlib import Path
step = steps = Steps()
D = Path("/tmp/wd_typing_files"); D.mkdir(parents=True, exist_ok=True)
NAMES = ["s_t10", "s_t20", "s_t30", "s_t40"]
for i, n in enumerate(NAMES): write_full(D / f"{n}.mzML", 0, seed=i)
r = Run(port=9011, wd="/tmp/wd_typing")
TIMES = "Object.fromEntries(ST.files.map(f => [f.name.replace('.mzML', ''), f.time]))"
# the redraw after a value is a zero-delay timer: keeping it in a queue is a busy page, without any clock in the test
BUSY = """() => { const st = window.setTimeout.bind(window); window.__q = []; window.__busy = false;
  window.setTimeout = (f, ms, ...a) => !ms && window.__busy ? __q.push(() => f(...a)) : st(f, ms, ...a);
  window.__free = () => { __busy = false; __q.splice(0).forEach(f => f()); }; }"""
MARK = "document.querySelector('#flist table').dataset.stale = '1'"
REDRAWN = "!!document.querySelector('#flist table') && !document.querySelector('#flist table[data-stale]')"
IN_TABLE = "!!document.activeElement.closest('#flist')"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [D / f"{n}.mzML" for n in NAMES]); show_table(pg)
        pg.evaluate(BUSY)
        time = lambda n: pg.locator("#flist input[data-k=time]").nth(n)
        row = lambda n: time(n).evaluate("x => x.closest('tr').querySelector('.ldname').title.replace('.mzML', '')")
        want = {n: 10 * (i + 1) for i, n in enumerate(NAMES)}
        def busy_commit(n, value):
            """`value` committed with Enter on row `n`: the redraw stays queued and the focus is on the row below."""
            time(n).click(); pg.keyboard.press("ControlOrMeta+a"); pg.keyboard.type(value)
            pg.evaluate("__busy = true"); pg.keyboard.press("Enter")
            want[row(n)] = float(value)
        def moving_row():
            busy_commit(0, "35")                     # the edit moves the file of row 0 in the list of files
            pg.keyboard.type("77")                   # typed in row 1 before the redraw
            want[row(1)] = 77
            pg.evaluate(MARK); pg.evaluate("__free()")
            assert time(1).input_value() == "77", time(1).input_value()
            pg.keyboard.press("Tab")
            wait_for_js(pg, REDRAWN)
            assert pg.evaluate(TIMES) == want, pg.evaluate(TIMES)
            assert pg.evaluate(IN_TABLE)
        step("text typed before the redraw reaches the file of its row, also when the files change places", moving_row)
        def undone():
            was = time(1).input_value()
            busy_commit(0, "50")
            pg.keyboard.type("9")
            pg.evaluate(MARK); pg.evaluate("__free()")
            assert not pg.evaluate(REDRAWN), "the table was drawn under the field being typed in"
            pg.keyboard.press("ControlOrMeta+a"); pg.keyboard.type(was)      # the old value again: nothing to commit
            pg.keyboard.press("Tab")
            wait_for_js(pg, REDRAWN)
            assert pg.evaluate(TIMES) == want, pg.evaluate(TIMES)
            assert pg.evaluate(IN_TABLE), pg.evaluate("document.activeElement.outerHTML.slice(0, 120)")
        step("a field put back to its old value leaves the table to redraw, and the focus stays", undone)
        def last_row():
            time(3).click(); pg.keyboard.press("ControlOrMeta+a"); pg.keyboard.type("1")
            want[row(3)] = 1
            pg.evaluate(MARK); pg.keyboard.press("Enter")
            wait_for_js(pg, REDRAWN)
            assert pg.evaluate(TIMES) == want, pg.evaluate(TIMES)
        step("Enter on the last row, which keeps the focus, redraws at once", last_row)
        def press(selector):
            """A click as a hand makes it: the zero-delay redraw has its turn while the button is still down."""
            x = pg.locator(selector); x.scroll_into_view_if_needed(); b = x.bounding_box()
            pg.mouse.move(b["x"] + b["width"] / 2, b["y"] + b["height"] / 2)
            pg.mouse.down(); pg.evaluate("new Promise(done => setTimeout(done, 100))"); pg.mouse.up()
        def typed(value):
            time(0).click(); pg.keyboard.press("ControlOrMeta+a"); pg.keyboard.type(value)
            want[row(0)] = float(value)
        of_row = lambda n, what: f"#flist tr:has(.ldname[title='{row(n)}.mzML']) {what}"
        def click_tick():
            typed("15")
            name = row(3)
            press(of_row(3, "input[data-k=use]"))
            wait_for_js(pg, f"ST.files.find(f => f.name === '{name}.mzML').use === false")
            wait_for_js(pg, f"!document.querySelector(\"#flist tr:has(.ldname[title='{name}.mzML']) input[data-k=use]\").checked")
            assert pg.evaluate(TIMES) == want, pg.evaluate(TIMES)
        step("one click ticks a box of another row right after typing", click_tick)
        def click_move():
            typed("16")
            press(of_row(2, "[data-mv]"))
            pg.locator("[role=menu]").first.wait_for(timeout=30000)
            pg.keyboard.press("Escape")
            assert pg.evaluate(TIMES) == want, pg.evaluate(TIMES)
        step("one click opens «Move» of another row right after typing", click_move)
        def click_remove():
            typed("17")
            gone = row(2)
            press(of_row(2, "button[data-rm]"))
            wait_for_js(pg, f"ST.files.some(f => f.name === '{gone}.mzML' && !f.use)")      # the browser closes the file and keeps its row, not ticked
            assert pg.evaluate(TIMES) == want, pg.evaluate(TIMES)
        step("one click removes another row right after typing", click_remove)
        def long_table():
            """Above 500 rows the table is drawn in pieces and its fields are wired with the last one: a value given before that is kept."""
            # invented rows beside the real ones; in each round the pieces after the first wait in a queue
            pg.evaluate("""() => { const one = ST.files[0];
              for (let i = 0; i < 600; i++) ST.files.push({ ...one, name: `more_${i}.mzML`, time: 1000 + i, use: false }); }""")
            for value, again in (("18", False), ("19", True)):
                pg.evaluate("""() => { const next = FRAME.next, held = []; FRAME.next = f => { held.push(f); };
                  window.__pieces = () => { FRAME.next = next; held.splice(0).forEach(f => next(f)); }; renderFiles(); }""")
                assert pg.locator("#flist tbody tr").count() < 600
                name = row(0)
                time(0).click(); pg.keyboard.press("ControlOrMeta+a"); pg.keyboard.type(value); pg.keyboard.press("Tab")
                if again: pg.evaluate("renderFiles()")      # something else asks for a redraw before the last piece
                pg.evaluate("__pieces()")
                wait_for_js(pg, f"ST.files.find(f => f.name === '{name}.mzML').time === {value}")
        step("a value left before the last piece of a long table is saved", long_table)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
print("ERRORS", [e for e in r.errs if e[0] != "console.warning"][:5])
sys.exit(1 if bad else 0)
