"""Opening a file with the mouse parked over the panels: the cursor of the TIC stays plain (muted colour). The colour highlight (pair-hi) is for a pointer that moves over the
linked spectrum, never for one that merely sits where a panel appears. Example file FullScan-0min. Run from the repo root: python3 tests_e2e/e2e_cursore_aperto.py"""
# covers: mzlab/web/pannelli.js, mzlab/web/app.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:300]))
CH = "E.panels.find(p => p.type === 'chrom')"; SP = "E.panels.find(p => p.type === 'spec')"
r = Run(port=8879, wd="/tmp/wd_cursore_aperto")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1500, "height": 1400})
        pg.goto(f"http://127.0.0.1:{r.port}/?telefono=0"); pg.wait_for_selector("#pick", state="attached")
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")]); pg.wait_for_selector('#opbtn', state='visible')
        pg.click("#opbtn"); pg.mouse.move(900, 600)           # the mouse is parked where the spectrum panel appears
        ready(pg); wait_for_js(pg, f"!!{SP} && !!{SP}._a"); frames(pg, 4)
        lit = lambda q: pg.evaluate(f"{q}.el.classList.contains('pair-hi')")
        def thin():
            assert not lit(CH) and not lit(SP), "pair-hi set without a pointer move"
            assert pg.evaluate(f"getComputedStyle({CH}.cl).borderLeftWidth") == "1px"
        step("a file opened under a parked mouse leaves the cursor line thin", thin)
        def moved():
            b = pg.evaluate(f"(() => {{ const q = {SP}.cv.getBoundingClientRect(); return [q.left + q.width / 2, q.top + q.height / 2]; }})()")
            pg.mouse.move(b[0], b[1]); pg.mouse.move(b[0] + 6, b[1] + 3); frames(pg, 3)
            assert lit(CH), "moving over the linked spectrum no longer lights the source"
            pg.mouse.move(2, 2); frames(pg, 3); assert not lit(CH)
        step("moving over the linked spectrum still lights the source, leaving clears it", moved)
        def still():
            # events with movementX 0, as WebKit sends them: new coordinates are a move, the same ones (a layout under a parked mouse) are not
            sent = lambda *xy: pg.evaluate(f"xy => {{ for (const [x, y] of xy) {SP}.el.dispatchEvent(new PointerEvent('pointermove', {{clientX: x, clientY: y}})); }}", [list(q) for q in xy])
            sent((500, 700), (500, 700)); assert not lit(CH), "lit under a parked mouse"
            sent((506, 703)); assert lit(CH), "a move with movementX 0 does not light the source"
        step("a move is known by its coordinates when the browser gives no movementX", still)
finally: r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
sys.exit(1 if bad else 0)
