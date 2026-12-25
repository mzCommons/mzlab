"""Ctrl+wheel zoom of the TIC and of the spectrum: one draw() of the zoomed panel per wheel step, and the picture is the one a fresh draw gives
(same y axis labels, same margins: nothing is drawn late). Three steps inside one frame of the TIC: one draw(), and the view three separate steps give."""
# covers: mzlab/web/grafici.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("zoom_un_disegno")
r = Run(port=8865, wd="/tmp/wd_zoom_un_disegno")
# counts every draw() of every panel: the page calls the global one, so the wrapper sees them all
COUNT = "window.__dr = []; if (!window.__drWrapped) { window.__drWrapped = true; const d0 = window.draw; window.draw = async function (p) { window.__dr.push(p && p.id); return d0.apply(this, arguments); }; } 0"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "B_FullMass-t0.mzML"], 6000, 1); ready(pg)
        PN = lambda typ: f"E.panels.find(p => p.type === '{typ}' && p.tab === E.tab)"
        def zoom_once(typ, dy):
            c = pg.evaluate(f"(() => {{ const p = {PN(typ)}; p.el.scrollIntoView({{block: 'center'}}); const q = p.cv.getBoundingClientRect(); return [q.left + q.width * 0.45, q.top + q.height * 0.5, p.id]; }})()")
            frames(pg); ready(pg)
            c = pg.evaluate(f"(() => {{ const p = {PN(typ)}, q = p.cv.getBoundingClientRect(); return [q.left + q.width * 0.45, q.top + q.height * 0.5, p.id]; }})()")
            pg.mouse.move(c[0], c[1]); frames(pg); pg.evaluate(COUNT)
            ctrl_wheel(pg, 0, dy); frames(pg, 4); ready(pg)
            n = pg.evaluate(f"window.__dr.filter(i => i === {c[2]}).length")
            shot = pg.evaluate(f"{PN(typ)}.cv.toDataURL()")
            pg.evaluate(f"draw({PN(typ)})"); frames(pg); ready(pg)
            return n, shot, pg.evaluate(f"{PN(typ)}.cv.toDataURL()")
        for typ, nm in (("chrom", "TIC"), ("spec", "spectrum")):
            def one(typ=typ):
                for dy in (-200, -200, 200):
                    n, a, b = zoom_once(typ, dy)
                    assert n == 1, f"{n} draw() calls for one wheel step"
                    assert a == b, "the picture after the wheel step differs from a fresh draw (late margins or labels)"
            step(f"{nm}: one draw() per Ctrl+wheel step, same picture as a fresh draw", one)
        def burst():
            # three steps dispatched in one task (a fast wheel or a trackpad): one drawing, and each step starts from the view the one before asked for
            WHEEL = f"""(n) => {{ const p = {PN('chrom')}, q = p.cv.getBoundingClientRect(), x = q.left + q.width * 0.45, y = q.top + q.height * 0.5;
              for (let i = 0; i < n; i++) p.cv.dispatchEvent(new WheelEvent('wheel', {{ deltaY: -100, ctrlKey: true, clientX: x, clientY: y, bubbles: true, cancelable: true }})); return p.id; }}"""
            ZOOM = f"{PN('chrom')}.zoom"
            pg.evaluate(f"(() => {{ const p = {PN('chrom')}; p.zoom = null; draw(p); }})()"); frames(pg, 3); ready(pg)
            for _ in range(3): pg.evaluate(WHEEL, 1); frames(pg, 3); ready(pg)
            want = pg.evaluate(ZOOM)
            pg.evaluate(f"(() => {{ const p = {PN('chrom')}; p.zoom = null; draw(p); }})()"); frames(pg, 3); ready(pg); pg.evaluate(COUNT)
            i = pg.evaluate(WHEEL, 3); frames(pg, 4); ready(pg)
            assert pg.evaluate(f"window.__dr.filter(k => k === {i}).length") == 1, pg.evaluate("window.__dr")
            got = pg.evaluate(ZOOM); assert got and all(abs(u - v) < 1e-9 for u, v in zip(got, want)), (got, want)
        step("TIC: three Ctrl+wheel steps in one frame = one draw(), the view of three steps", burst)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
