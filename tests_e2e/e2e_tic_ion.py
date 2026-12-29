"""Ion under the TIC (tic-ion.js, api/tic_ion): on a peak the ion that makes it is shaded, where nothing rises nothing is drawn, the shade goes with the pointer; with the arrow keys and with a finger it follows the cursor line, and Esc takes it away."""
# covers: mzlab/web/tic-ion.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = Steps()
P = "E.panels.find(q=>q.type==='chrom'&&q.kind==='tic')"
TOP = "s=>s.y.indexOf(Math.max(...s.y))"
SHADE = "document.querySelectorAll('canvas.tic-ion').length"
r = Run(port=8973, wd="/tmp/wd_tic_ion")


def start(pg):
    pg.set_input_files("#pick", [str(ROOT / "mzlab" / "web" / "esempi" / "FullScan-10min.mzML")])
    pg.click("text=Load data"); ready(pg)
    wait_for_js(pg, f"!!({P}?._a?.sr?.length)")


def place(pg, pick):
    """The screen point of the scan chosen by `pick`, a function of the TIC trace."""
    return pg.evaluate(f"(()=>{{const p={P},a=p._a,s=a.sr[0],b=p.cv.getBoundingClientRect(),i=({pick})(s);p._tion=null;return [b.x+a.X(s.x[i]),b.y+a.H/2]}})()")


def answer(pg):
    wait_for_js(pg, f"!!({P}._tion)"); frames(pg)
    return pg.evaluate(f"{P}._tion")


def at(pg, pick):
    """The pointer over that scan; a pixel can be the one of a scan beside it."""
    x, y = place(pg, pick)
    pg.mouse.move(x - 9, y); wait_for_js(pg, "!!window.TICION"); pg.mouse.move(x, y)
    wait_for_js(pg, f"(()=>{{const p={P};return !!p._tion&&Math.abs(p._tion.i-({pick})(p._a.sr[0]))<4}})()"); frames(pg)
    return pg.evaluate(f"{P}._tion")


def mouse(pg):
    def peak():
        t = at(pg, TOP); assert t["mz"] > 0 and t["y"] > 0, t
        assert pg.evaluate(SHADE) == 1
        assert pg.evaluate(f"document.querySelector('canvas.tic-ion').offsetHeight==={P}.cv.offsetHeight"), "the shade covers the whole plot from its first drawing"
        box = pg.evaluate(f"(()=>{{const t={P}.tip;return t.hidden?'':t.innerText}})()"); assert "m/z" not in box, ("the box holds the time alone", box)
        own = pg.evaluate(f"(async()=>{{const p={P},s=p._a.sr[0];return (await J(`api/tic_ion?k=${{s.k}}&rt=${{s.x[{t['i']}]}}&level=1`)).ion.mz}})()")
        assert t["mz"] == own, (t, own)
    steps("the tallest peak: the ion the engine names is shaded", peak)

    def flat():
        t = at(pg, "s=>Math.round(s.x.length*.45)"); assert t["mz"] == 0 and pg.evaluate(SHADE) == 0, t
    steps("no peak: nothing is drawn", flat)

    def away():
        at(pg, TOP); pg.mouse.move(3, 3); wait_for_js(pg, SHADE + "===0")
    steps("the pointer leaves: the shade goes", away)

    def keyboard():
        x, y = place(pg, TOP); pg.mouse.click(x, y); pg.mouse.move(3, 3); wait_for_js(pg, SHADE + "===0")
        pg.evaluate(f"{P}._tion=null"); pg.keyboard.press("ArrowRight"); pg.keyboard.press("ArrowLeft")
        t = answer(pg); assert t["mz"] > 0, t
        wait_for_js(pg, SHADE + "===1")
        assert "m/z" in pg.evaluate(f"{P}.ch.getAttribute('aria-valuetext')")
        pg.keyboard.press("Escape"); wait_for_js(pg, SHADE + "===0")
    steps("the arrow keys: the shade follows the cursor line and its handle says the ion, Esc takes it away", keyboard)


def finger(pg):
    def tap():
        x, y = place(pg, TOP); pg.touchscreen.tap(x, y)
        wait_for_js(pg, SHADE + "===1"); t = answer(pg); assert t["mz"] > 0, t
        assert abs(pg.evaluate(f"{P}.cur-{P}._a.sr[0].x[({TOP})({P}._a.sr[0])]")) < .05
    steps("a tap on the peak: its ion stays shaded at the cursor line", tap)


try:
    with sync_playwright() as p:
        pg = r.page(p); start(pg); mouse(pg); r.b.close()
        pg = r.page(p, touch=True, viewport={"width": 1180, "height": 820}); start(pg); finger(pg)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
