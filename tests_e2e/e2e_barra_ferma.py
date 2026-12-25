"""Panel bar stays put: stepping scan by scan (arrows or pointer) never moves the tool buttons."""
# covers: mzlab/web/pbar.js, mzlab/web/app.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
POS = "[...document.querySelectorAll('#pbar .pbtools [data-a]')].filter(b=>b.offsetParent).map(b=>Math.round(b.getBoundingClientRect().left*10)/10)"
HD = "(()=>{const h=E.panels.find(p=>p.type==='spec').el.querySelector('.hd');return [...h.querySelectorAll('.corrb,.ci,.bt,.x')].filter(b=>b.offsetParent).map(b=>Math.round(b.getBoundingClientRect().left))})()"
r = Run(port=8884, wd="/tmp/wd84")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [mz("B_FullMass-t0")])
        pg.click("text=Load data"); ready(pg)
        rt = pg.evaluate("()=>{const s=E.panels[0]._a.sr[0];let m=0;s.ys.forEach((v,i)=>{if(v>s.ys[m])m=i});return s.x[m]}")
        def stable():
            c = pg.evaluate("""([x])=>{const p=E.panels[0],r=p.cv.getBoundingClientRect();return {px:r.left+p._a.X(x),py:r.top+r.height/2}}""", [rt])
            pg.mouse.click(c["px"], c["py"]); wait_for_js(pg, "E.active===E.panels[0] && E.panels[0].cur!=null")
            pg.mouse.move(2, 2); frames(pg, 3)
            base = pg.evaluate(POS); assert len(base) > 2, base
            seen = set()
            for k in ["ArrowRight"] * 6 + ["ArrowLeft"] * 12:
                c0 = pg.evaluate("E.panels[0].cur"); pg.keyboard.press(k); wait_for_js(pg, f"E.panels[0].cur!=={c0}"); frames(pg, 2)
                seen.add(pg.evaluate("(document.querySelector('#pbar .pbread')||{}).textContent||''"))
                assert pg.evaluate(POS) == base, (k, base, pg.evaluate(POS))
            assert len(seen) > 2, ("the reading never changed", seen, pg.evaluate("E.panels[0].cur"))
        step("tool buttons keep their position over many scans", stable)
        def hover():
            base = pg.evaluate(POS)
            box = pg.evaluate("(()=>{const r=E.panels[0].cv.getBoundingClientRect();return [r.left,r.top,r.width,r.height]})()")
            for f in (0.15, 0.4, 0.6, 0.9):
                pg.mouse.move(box[0] + box[2] * f, box[1] + box[3] / 2); frames(pg, 2)
                assert pg.evaluate(POS) == base, (f, base, pg.evaluate(POS))
            pg.mouse.move(2, 2); frames(pg, 2); assert pg.evaluate(POS) == base, "after leaving"
        step("tool buttons keep their position under the pointer", hover)
        def long_text():
            # a reading or a time longer than usual (big counts, 3-digit minutes) must not push the buttons
            base = pg.evaluate(POS); hd0 = pg.evaluate(HD)
            pg.evaluate("""()=>{const e=document.querySelector('#pbar .pbread');if(e)e.textContent='123.456 min · 9.87654321e+12 counts per second';
                const r=E.panels.find(p=>p.type==='spec').el.querySelector('.rtl');r.textContent='123.45 min'}""")
            frames(pg, 2)
            assert pg.evaluate(POS) == base, ("bar", base, pg.evaluate(POS))
            assert pg.evaluate(HD) == hd0, ("header", hd0, pg.evaluate(HD))
        step("long reading and 3-digit time do not move the buttons", long_text)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
bad = [s for s in steps if s[1] != "ok"]; sys.exit(1 if bad else 0)
