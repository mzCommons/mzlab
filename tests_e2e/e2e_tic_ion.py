"""Ion under the TIC (tic-ion.js): on a peak the base peak of the scan is shaded, on the background nothing is shaded and the label says it, the overlay goes with the pointer."""
# covers: mzlab/web/tic-ion.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
P = "E.panels.find(q=>q.type==='chrom'&&q.kind==='tic')"
r = Run(port=8973, wd="/tmp/wd_tic_ion")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(ROOT / "mzlab" / "web" / "esempi" / "FullScan-10min.mzML")]); pg.wait_for_timeout(1000)
        pg.click("text=Load data"); ready(pg)
        def at(pick):      # the pointer on the scan chosen by `pick`, a function of the TIC trace
            x, y = pg.evaluate(f"(()=>{{const p={P},a=p._a,s=a.sr[0],b=p.cv.getBoundingClientRect(),i=({pick})(s);p._tion=null;return [b.x+a.X(s.x[i]),b.y+a.H/2]}})()")
            pg.mouse.move(x - 3, y); pg.mouse.move(x, y); pg.wait_for_function(f"!!({P}._tion)"); pg.wait_for_timeout(300)
            return pg.evaluate(f"{P}._tion")
        def peak():
            t = at("s=>s.y.indexOf(Math.max(...s.y))"); assert t["up"] and t["y"] > 0, t
            assert pg.locator("canvas.tic-ion").count() == 1
        step("the tallest peak: its base peak is shaded", peak)
        def flat():
            t = at("s=>Math.round(s.x.length*.45)"); assert not t["up"], t
        step("no peak: nothing is shaded", flat)
        def away():
            pg.mouse.move(3, 3); pg.wait_for_timeout(200); assert pg.locator("canvas.tic-ion").count() == 0
        step("the pointer leaves: the overlay goes", away)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
