"""Typed top of the intensity axis of a spectrum (Parameters popover): it holds over an m/z zoom and over a reload, empty = automatic, a bad value is refused."""
# covers: mzlab/web/spettro.js, mzlab/web/picchi.js, mzlab/web/scroll.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_asse_y_fisso.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
SPEC = "E.panels.find(p=>p.type==='spec'&&p.link!=null)"
CH = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')"
r = Run(port=8893, wd="/tmp/wd93")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 2")
        pg.click("text=Load data"); ready(pg)
        pg.evaluate(f"{CH}.el.scrollIntoView({{block:'center'}})"); frames(pg, 3)
        c = pg.evaluate(f"(()=>{{const p={CH},q=p.cv.getBoundingClientRect();return {{x:q.left+p._a.X(14.3),y:q.top+p._a.Y(0)}}}})()")
        pg.mouse.click(c["x"], c["y"] - 40); wait_for_js(pg, SPEC + "._a"); ready(pg)
        def type_value(v):
            pg.evaluate(f"{SPEC}.el.scrollIntoView({{block:'center'}})")
            bar(pg, ".pnl.spec", "par")
            f = pg.locator(".sp-pop [data-s=ymaxFix]"); f.fill(str(v)); f.dispatch_event("change"); frames(pg, 3)
        def typed():
            auto = pg.evaluate(f"{SPEC}._a.ymax")
            type_value(1234)
            assert pg.evaluate(f"{SPEC}.ymaxFix") == 1234 and pg.evaluate(f"{SPEC}._a.ymax") == 1234, "the axis top is the typed value"
            assert pg.evaluate(f"{SPEC}.lock") in (None, False) and auto != 1234
        step("typed top of the intensity axis is used", typed)
        def zoom_holds():
            pg.evaluate(f"(()=>{{const p={SPEC},a=p._a;p.zoom=[a.x0+(a.x1-a.x0)*0.3,a.x1-(a.x1-a.x0)*0.3];draw(p)}})()"); frames(pg, 3)
            assert pg.evaluate(f"{SPEC}._a.ymax") == 1234, "survives an m/z zoom"
        step("it survives an m/z zoom", zoom_holds)
        def bad_value():
            if not pg.locator(".sp-pop").count(): bar(pg, ".pnl.spec", "par")      # the popover stays open after a change
            f = pg.locator(".sp-pop [data-s=ymaxFix]"); f.fill("abc"); f.dispatch_event("change"); frames(pg, 3)
            assert pg.evaluate(f"{SPEC}.ymaxFix") == 1234, "a refused text keeps the previous value"
            assert pg.locator(".sp-pop .xr-msg").count() >= 1 or pg.locator(".xr-msg").count() >= 1, "a message says why"
        step("a bad value is refused with a message", bad_value)
        def reload():
            saved(pg); pg.reload(); ready(pg); wait_for_js(pg, "E.panels.some(p=>p.type==='spec')")
            assert pg.evaluate("(E.panels.find(p=>p.type==='spec')||{}).ymaxFix") == 1234, "kept after a reload"
        step("it is kept in the saved session", reload)
        def empty():
            pg.evaluate("E.panels.find(p=>p.type==='spec').el.scrollIntoView({block:'center'})")
            bar(pg, ".pnl.spec", "par")
            f = pg.locator(".sp-pop [data-s=ymaxFix]"); f.fill(""); f.dispatch_event("change"); frames(pg, 3)
            assert pg.evaluate("E.panels.find(p=>p.type==='spec').ymaxFix") in (None, 0), "empty = automatic"
        step("empty goes back to automatic", empty)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
r.report() if bad or r.errs else None
sys.exit(1 if bad else 0)
