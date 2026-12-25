"""Panel bar reading: the text with the pointer/cursor values changes as the mouse moves, but the bar's buttons stay at the same x (the reading has a fixed width)."""
# covers: mzlab/web/pbar.js, mzlab/web/app.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:240]))
r = Run(port=8887, wd="/tmp/wd_pbar_fix")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 1000})
        stage(pg, [mz("B_FullMass-t0")])
        pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg); frames(pg, 8)
        P = "E.panels.find(p=>p.type==='chrom')"
        pg.evaluate(f"setActive({P})")
        def pos():
            return pg.evaluate("(()=>{const r=document.querySelector('#pbar .pbread');const b=document.querySelector('#pbar [data-a=fit]');return {rd:r?r.textContent:'',w:r?r.getBoundingClientRect().width:0,x:b.getBoundingClientRect().x}})()")
        def pointer():
            c = pg.evaluate(f"(()=>{{const q={P}.cv.getBoundingClientRect();return {{x:q.x,y:q.y+q.height*0.5,w:q.width}}}})()")
            seen = []
            for f in (0.2, 0.35, 0.5, 0.65, 0.8, 0.9):
                pg.mouse.move(c["x"] + c["w"] * f - 15, c["y"]); pg.mouse.move(c["x"] + c["w"] * f, c["y"], steps=3)
                wait_for_js(pg, "!!document.querySelector('#pbar .pbread')"); frames(pg, 2); seen.append(pos())
            assert len({s["rd"] for s in seen}) > 2, seen
            assert len({round(s["x"], 1) for s in seen}) == 1, [(s["rd"], s["x"]) for s in seen]
            assert len({round(s["w"], 1) for s in seen}) == 1, [(s["rd"], s["w"]) for s in seen]
            return seen[0]
        step("the buttons do not move while the pointer reading changes", pointer)
        def cursor():
            pg.mouse.move(5, 5); frames(pg, 3)
            before = pos()           # no reading: the slot is reserved, so the buttons are where they will stay (no layout shift when it appears)
            xs = []
            for t in (3.0, 10.0, 15.5):
                pg.evaluate(f"(()=>{{const p={P};p.cur={t};cursorLine(p);}})()")
                frames(pg, 3); xs.append(pos())
            assert all(s["rd"].startswith(f"{t:.2f} min") for s, t in zip(xs, (3.0, 10.0, 15.5))), xs      # the cursor reading, without the word «Cursor»
            assert len({round(s["x"], 1) for s in xs}) == 1, xs
            if not before["rd"]: assert round(before["x"], 1) == round(xs[0]["x"], 1), (before, xs[0])
        step("the buttons do not move with the cursor line reading", cursor)
        print([e for e in r.errs if e[0] != "console.warning"])
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
sys.exit(1 if bad else 0)
