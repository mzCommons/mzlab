# e2e_legenda_resta: the «N traces» list of an overlay stays open while files are hidden one after another, shows one file per row, and closes on Esc or a click outside
# covers: mzlab/web/grafici.js
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
N = 6
OPEN = "(() => { const c = document.querySelector('.pnl.chrom .lgc'); return !!c && c.getAttribute('aria-expanded') === 'true' && document.querySelector('.pnl.chrom .lgl').offsetWidth > 0; })()"
d = tempfile.mkdtemp(); r = Run(port=8879, wd="/tmp/wd_legenda_resta")
try:
    with sync_playwright() as p:
        names = []
        for i in range(N):
            f = f"{d}/sample_t{i}.mzML"; shutil.copy(mz("B_FullMass-t0"), f); names.append(f)
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 900})
        pg.set_input_files("#pick", names); pg.wait_for_selector("text=Load data"); pg.click("text=Load data"); ready(pg)
        pg.evaluate("() => { const g = document.querySelector('input.gall'); if (g && !g.checked) g.click(); }"); wait_for_js(pg, "E.files.length >= %d && E.files.every(f => f.vis)" % N); frames(pg)
        def stays():
            pg.click(".pnl.chrom .lgc"); frames(pg); assert pg.evaluate(OPEN), "the list did not open"
            for i in (1, 3):
                pg.locator(".pnl.chrom .lgl .tg").nth(i).click(); frames(pg)
                assert pg.evaluate(OPEN), f"the list closed after hiding file {i}"
            assert pg.evaluate("Object.keys(stackOrder().find(x => x.type === 'chrom').hid).length") == 2
        step("hiding two files in a row: the list stays open", stays)
        def column():
            tops = pg.evaluate("[...document.querySelectorAll('.pnl.chrom .lgl .tg')].map(e => Math.round(e.getBoundingClientRect().top))")
            assert len(tops) == N and len(set(tops)) == N, tops
        step("one file per row", column)
        def closes():
            pg.keyboard.press("Escape"); frames(pg); assert not pg.evaluate(OPEN), "Esc did not close it"
            pg.click(".pnl.chrom .lgc"); frames(pg); assert pg.evaluate(OPEN)
            pg.mouse.move(5, 880); pg.mouse.click(5, 880); frames(pg)
            assert pg.get_attribute(".pnl.chrom .lgc", "aria-expanded") == "false", "a click outside did not close it"
        step("Esc or a click outside closes it", closes)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
