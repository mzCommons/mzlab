"""Chromatogram cursor: the mouse box, the pass-over line and the handle say only the time («14.33 min»), the peak labels the number alone («14.33»), never the m/z (it is in the title and the legend). TIC and XIC."""
# covers: mzlab/web/tic-ion.js
import sys, os, re; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
TIME = re.compile(r"^\d+\.\d{2} min$")
def probe(pg, sel):
    P = f"E.panels.find(p=>p.type==='{sel}')"
    c = pg.evaluate(f"(()=>{{const p={P},q=p.cv.getBoundingClientRect();return {{x:q.x+q.width*0.5,y:q.y+q.height*0.5}}}})()")
    pg.mouse.move(c["x"] - 20, c["y"]); pg.mouse.move(c["x"], c["y"], steps=4)
    pg.evaluate(f"setActive({P})")
    pg.mouse.move(c["x"] - 20, c["y"]); pg.mouse.move(c["x"], c["y"], steps=4)
    wait_for_js(pg, "!!document.querySelector('#pbar .pbread')")
    assert pg.evaluate(f"{P}.el.querySelector('.tip').hidden"), "one file, one trace: the box stays hidden, the bar shows the reading"
    tip = pg.evaluate("document.querySelector('#pbar .pbread').textContent.split(' · ')[0]")
    rd = pg.evaluate(f"{P}.rd.textContent")
    lbl = pg.evaluate(f"({P}._a.lbls||[]).filter(l=>l.etpk).map(l=>l.text)")
    cur = pg.evaluate(f"(()=>{{const p={P};p.cur=10;cursorLine(p);return p.ch.getAttribute('aria-valuetext')}})()")
    return tip, rd, lbl, cur
r = Run(port=8886, wd="/tmp/wd86")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [mz("B_FullMass-t0")])
        pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg); frames(pg, 8)
        def check(sel):
            tip, rd, lbl, cur = probe(pg, sel); print(sel, tip, rd, lbl, cur)
            assert tip and TIME.match(tip), tip
            assert TIME.match(rd), rd
            assert lbl and all(re.match(r"^\d+\.\d{2}$", t) for t in lbl), lbl          # on the plot the peak label is the number alone ("min" is in the data table)
            assert TIME.match(cur), cur
        step("TIC: the time with «min» in the mouse box, the line and the handle, the number alone in the peak labels, no m/z", lambda: check("chrom"))
        def xic():
            pg.evaluate("xicDirect(194.2)"); ready(pg); frames(pg, 10)
            pg.wait_for_function("(()=>{const p=E.panels.find(p=>p.type==='xic');return p&&p._a&&p._a.sr&&p._a.sr.length})()", timeout=15000); frames(pg, 6)
            check("xic")
        step("XIC: the same, no m/z next to the time", xic)
        def on_tick():
            # «Go to RT 18» from the search: the cursor is at exactly 18 (no snap to a scan) and its line sits on the pixel of the 18 tick, with a fractional zoom too
            pg.evaluate("loadScript('ricerca.js')"); wait_for_js(pg, "typeof ricGoRt==='function'")      # the search part loads on its first use
            for z in ("null", "[17.3, 19.1]"):
                pg.evaluate(f"(()=>{{const p=E.panels.find(p=>p.type==='chrom');if({z})zoomTo(p,...{z});else{{p.zoom=null;draw(p)}};ricGoRt(18)}})()"); frames(pg, 6)      # the draw may finish on a later frame: measure after it
                d = pg.evaluate("(()=>{const p=E.panels.find(p=>p.type==='chrom'),a=p._a,cv=p.cv.getBoundingClientRect(),l=p.cl.getBoundingClientRect();return {z:p.zoom,cur:p.cur,line:l.left-cv.left,tick:Math.round(a.X(18))}})()")
                assert d["cur"] == 18, d
                assert abs(d["line"] - d["tick"]) < 0.01, d
        step("search «18 min»: the cursor is at 18 and its line is on the pixel of the tick", on_tick)
        print([e for e in r.errs if e[0] != "console.warning"])
        assert not pg.evaluate("window.MZLAB_LR_MISS&&window.MZLAB_LR_MISS.length")
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
sys.exit(1 if bad else 0)
