"""DDA-FLAG-HIT: a ▼ flag of a Full Scan can always be reached and clicked: the pointer on the triangle (also a few pixels to the side, over the peak or the m/z label
next to it) names that flag and a click opens its MS2, even when the flag sits beside the next peak."""
# covers: mzlab/web/dda-marcatori.js, mzlab/web/dda.js, mzlab/web/eventi.js, mzlab/web/peak-info.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("ddahit")
r = Run(port=8981, wd="/tmp/wdddahit")
TRIO = "(()=>{const s1=E.panels.find(p=>p.type==='spec'&&p.duo!=null),c=s1&&E.panels.find(p=>p.id===s1.link),s2=s1&&E.panels.find(p=>p.id===s1.duo);return {c,s1,s2}})()"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._a&&t.s2&&DDA.ready(t.s1.k)})()", 60000); ready(pg)
        pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.mk=2;t.c.el.scrollIntoView({block:'center'})})()")
        par = pg.evaluate("(()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k);return [...D.byParent.keys()].filter(s=>D.ms1pos.has(s)&&D.byParent.get(s).length>1).slice(3,4).map(s=>({rt:D.ms1.rt[D.ms1pos.get(s)]}))[0]})()")
        b = pg.evaluate("(rt=>{const t=" + TRIO + ";const a=t.c._a,r=t.c.cv.getBoundingClientRect();return {x:r.left+M.l+(rt-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r),y:r.top+a.H/2}})", par["rt"])
        pg.mouse.click(b["x"], b["y"]); ready(pg)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";const d=t.s1._a&&t.s1._a.data&&t.s1._a.data[0]&&t.s1._a.data[0].d;return d&&d.scans===1&&(t.s1._a.flags||[]).length>1})()")
        def pt(i, dx):       # screen point of the triangle `i`, shifted by dx pixels
            return pg.evaluate("([i,dx])=>{const t=" + TRIO + ";const f=t.s1._a.flags[i],r=t.s1.cv.getBoundingClientRect();return {x:r.left+f.px+dx,y:r.top+f.py-4}}", [i, dx])
        n = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s1._a.flags.length})()")
        def names():
            for i in range(n):
                for dx in (-5, 0, 5):
                    q = pt(i, dx); pg.mouse.move(q["x"], q["y"])
                    hit = pg.evaluate("([x,y])=>{const t=" + TRIO + ";const r=t.s1.cv.getBoundingClientRect();const l=DDAMARK.flagAt(t.s1,x-r.left,y-r.top);return l?{fl:l.fl,j:t.s1._a.flags.map(f=>f.j)}:null}", [q["x"], q["y"]])
                    own = pg.evaluate("(i=>{const t=" + TRIO + ";return t.s1._a.flags[i].j})", i)
                    assert hit and hit["fl"] == own, (i, dx, hit, own)
        step("the pointer on a triangle (and 5 px to either side) names that flag", names)
        def click():
            for i in (n - 1,):       # the MS2 opens zoomed on its precursor, so one click per scan: the last flag, the one most pushed aside
                try: wait_for_js(pg, "(()=>{const t=" + TRIO + ";return (t.s1._a.flags||[]).length>=" + str(n) + "})()", 8000)
                except Exception: raise AssertionError(("flags", i, n, pg.evaluate("(()=>{const t=" + TRIO + ";const d=t.s1._a.data[0].d;return {n:(t.s1._a.flags||[]).length,scans:d.scans,sid:d.sid,s2:t.s2.sid}})()")))
                own, precursor = pg.evaluate("(i=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k),j=t.s1._a.flags[i].j;return [D.sid[j],D.prec[j]]})", i)
                q = pt(i, 0); pg.mouse.click(q["x"], q["y"]); ready(pg)
                try: wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid===" + str(own) + "})()", 5000)
                except Exception: raise AssertionError(("click", i, n, own, pg.evaluate("(()=>{const t=" + TRIO + ";return {s2:t.s2.sid,auto:t.s2.auto,fl:t.s1._a.flags.map(f=>[f.j,Math.round(f.px),Math.round(f.py)]),ev:window.__dbg}})()")))
                wait_for_js(pg, f"(()=>{{const d={TRIO}.s2._a?.data[0]?.d;return d?.sid==={own} && d.mz.length}})()", 10000)
                assert precursor > 0 and pg.evaluate(f"{TRIO}.s2.prec == null")
                pg.evaluate(f"{TRIO}.s2.cv.focus()")
                pg.keyboard.press("p")
                assert pg.evaluate(f"{TRIO}.s2.meas?.ref") == precursor, "ruler did not start at the scan precursor"
        step("a click on the last triangle opens its MS2 and p starts the ruler at its precursor", click)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
