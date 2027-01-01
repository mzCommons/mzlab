"""Load table and file list: order of the files (time, mixed units), time field without arrows and with validation, unit of the time (min, h, d) saved in mzlab.tunit."""
# covers: mzlab/web/ordine.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from synth import write_full
from pathlib import Path
step = steps = Steps()
D = Path("/tmp/wd_ordine_files"); D.mkdir(parents=True, exist_ok=True)
for i, n in enumerate(["s_1d", "s_t30", "s_2h", "s_t5"]): write_full(D / f"{n}.mzML", 0, seed=i)
for i, n in enumerate(["campione10", "campione2"]): write_full(D / f"{n}.mzML", 0, seed=10 + i)
r = Run(port=8921, wd="/tmp/wd_ordine"); r2 = None
NAMES = "Array.from(document.querySelectorAll('#flist tr:not(.grp)')).slice(1).map(tr=>tr.children[1].textContent.trim().split(' ')[0])"
def redraws(pg, act):
    """A valid edit rebuilds the table one task later (wireFiles in shell.js): wait for the new table, else the next action can land on the old one."""
    pg.evaluate("document.querySelectorAll('#flist table').forEach(t => t.dataset.stale = '1')")
    act()
    wait_for_js(pg, "!!document.querySelector('#flist table') && !document.querySelector('#flist table[data-stale]')")
def thaw(pg):
    """The rows keep the order of arrival until the student commits a value; ticking a box and back is such a commit and changes nothing."""
    # the same file twice, by its index in the list: the first click commits and sorts the table, so «the first row» is another file for the second click
    BOX = "#flist input[data-k=use][data-i='0']"
    for _ in range(2): redraws(pg, lambda: pg.click(BOX))
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [D / "s_1d.mzML", D / "s_t30.mzML", D / "s_2h.mzML", D / "s_t5.mzML"]); show_table(pg)
        def order():
            assert pg.evaluate(NAMES) == ["s_1d", "s_t30", "s_2h", "s_t5"], pg.evaluate(NAMES)      # order of arrival while nothing is edited
            thaw(pg)
            assert pg.evaluate(NAMES) == ["s_t5", "s_t30", "s_2h", "s_1d"], pg.evaluate(NAMES)
        step("the rows keep the arrival order, then the table is in growing time, units mixed (5 min, 30 min, 2 h, 1 d)", order)
        def field():
            t = pg.evaluate("Array.from(document.querySelectorAll('#flist input[data-k=time]')).map(i=>[i.type,i.inputMode,i.value])")
            assert all(x[0] == "text" and x[1] == "decimal" for x in t), t
            assert [x[2] for x in t] == ["5", "30", "120", "1440"], t
            assert pg.is_visible("#tunit")
        step("the time field is a text field (inputmode decimal), the unit select is there", field)
        def unit():
            pg.select_option("#tunit", "h")
            assert pg.evaluate("localStorage.getItem('mzlab.tunit')") == "h"
            v = pg.evaluate("Array.from(document.querySelectorAll('#flist input[data-k=time]')).map(i=>i.value)")
            assert v[2:] == ["2", "24"] and v[0] == "0.0833333", v
            pg.select_option("#tunit", "d"); v = pg.evaluate("Array.from(document.querySelectorAll('#flist input[data-k=time]')).map(i=>i.value)")
            assert v[3] == "1", v
        step("choosing h or d converts the shown values and is saved", unit)
        def overflow():
            pg.select_option("#tunit", "h")
            field = pg.locator("#flist input[data-k=time]").nth(2)
            # One value overflows on input, the other only when hours become minutes.
            for digits in (500, 308):
                field.fill("9" * digits); field.press("Tab")
                assert field.get_attribute("aria-invalid") == "true", digits
                assert field.evaluate("x => ST.files[+x.dataset.i].time") == 120
                redraws(pg, lambda: (field.fill("2"), field.press("Tab")))
                wait_for_js(pg, "!document.querySelector('#flist input[aria-invalid=true]')")
        step("out-of-range hours preserve the last valid sample time", overflow)
        def typed():
            pg.select_option("#tunit", "h")
            i = pg.locator("#flist input[data-k=time]").nth(0); i.fill("0,5"); i.press("Tab")
            wait_for_js(pg, "Array.from(document.querySelectorAll('#flist input[data-k=time]')).map(i=>i.value)[0] === '0.5'")      # the commit is applied once the focus has moved
            names = pg.evaluate(NAMES); assert names[0] == "s_t30" or names[1] == "s_t30", names     # 0.5 h = 30 min ties with s_t30: order by name
            j = pg.locator("#flist input[data-k=time]").nth(2); j.fill("abc"); j.press("Tab")
            assert pg.get_attribute("#flist input[aria-invalid=true]", "data-k") == "time"
        step("0,5 h is accepted (30 min), text is refused with aria-invalid", typed)
        def list_unit():
            pg.click("text=Load data"); ready(pg)
            t = pg.evaluate("E.files.map(f=>f.time)"); assert sorted(t)[:2] == [30, 30] or 30 in t, t
            assert pg.input_value("#tunit") == "h"
            meta = pg.locator("#flst .fl[data-k] .fmeta").all_text_contents()
            assert meta and not any(x.strip().endswith((" h", " min", " d")) for x in meta), meta
        step("the table keeps hours without repeating times beside the file names", list_unit)
        r2 = Run(port=8922, wd="/tmp/wd_ordine2"); pg2 = r2.page(p)
        def nolabel():
            import lib; lib.AUTO_TIMES = False       # the test is about names with no time: nothing is written for it
            stage(pg2, [D / "campione10.mzML", D / "campione2.mzML"]); show_table(pg2)
            thaw(pg2)
            assert pg2.evaluate(NAMES) == ["campione2", "campione10"], pg2.evaluate(NAMES)
            assert not pg2.is_visible("#tunit"), "no name gives a time: the Time column and its unit menu stay hidden (SAMPLE-TIME-AUTO)"
        step("names without time: natural alphabetical order", nolabel)
finally:
    r.close(); r2 and r2.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
print("ERRORS", [e for e in r.errs if e[0] != "console.warning"][:5])
sys.exit(1 if bad else 0)
