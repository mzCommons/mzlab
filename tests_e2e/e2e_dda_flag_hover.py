"""DDA-FLAG-HOVER-REACH: the triangle of a peak can be reached with the mouse. With the markers off or at state 1, a ▼/▽ shows while the pointer is on its peak; when the
neighbours push it aside, the pointer on the way to it must not hand the hover to the next peak (the triangle vanished under the pointer), and a short gap or a diagonal
path does not drop it either. A finger (a tap is a move, then a click) on a triangle shows it."""
# covers: mzlab/web/dda-marcatori.js, mzlab/web/picchi.js, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("ddahover")
r = Run(port=8982, wd="/tmp/wdddahover")
TRIO = "(()=>{const s=E.panels.find(p=>p.type==='spec'&&p.duo!=null),c=s&&E.panels.find(p=>p.id===s.link);return {c,s1:s}})()"
KEY = "(b=>b.fl!=null?b.fl:'n'+b.nb[0])"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._a&&DDA.ready(t.s1.k)})()", 60000); ready(pg)
        pg.evaluate("(()=>{const t=" + TRIO + ";t.c.el.scrollIntoView({block:'center'})})()")
        par = pg.evaluate("(()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k);return [...D.byParent.keys()].filter(s=>D.ms1pos.has(s)&&D.byParent.get(s).length>1).slice(3,4).map(s=>({rt:D.ms1.rt[D.ms1pos.get(s)]}))[0]})()")
        b = pg.evaluate("(rt=>{const t=" + TRIO + ";const a=t.c._a,r=t.c.cv.getBoundingClientRect();return {x:r.left+M.l+(rt-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r),y:r.top+a.H/2}})", par["rt"])
        pg.mouse.click(b["x"], b["y"]); ready(pg)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";const d=t.s1._a&&t.s1._a.data&&t.s1._a.data[0]&&t.s1._a.data[0].d;return d&&d.scans===1&&(t.s1._a.flags||[]).length>1})()")
        pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.mk=0;draw(t.s1)})()")        # the markers off: only the triangle of the peak under the pointer shows
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return (t.s1._a.lbls||[]).length>1&&t.s1.mk===0})()")
        # the flag pushed farthest from its peak: its triangle is the one the pointer has to travel to
        def farthest():
            return pg.evaluate("(()=>{const t=" + TRIO + ";const l=t.s1._a.lbls.filter(b=>b.fl!=null&&b.tx!=null).map(b=>({k:(" + KEY + ")(b),d:Math.abs(b.tx-b.peakX)}));l.sort((u,v)=>v.d-u.d);return l[0]})()")
        K = farthest()["k"]
        def where():       # screen points: on the peak (the strip of the triangle's row), on the triangle
            return pg.evaluate("(k=>{const t=" + TRIO + ";const r=t.s1.cv.getBoundingClientRect(),b=t.s1._a.lbls.find(b=>(b.fl!=null||b.nb)&&(" + KEY + ")(b)===k);const y=r.top+b.ty-4;return {a:{x:r.left+b.peakX,y},z:{x:r.left+b.tx,y},d:Math.abs(b.tx-b.peakX)}})", K)
        w = where()
        def mk(): return pg.evaluate("(()=>{const t=" + TRIO + ";return t.s1._mk})()")
        def on_peak():
            pg.mouse.move(w["a"]["x"], w["a"]["y"]); wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._mk===" + repr(K) + "})()", 3000)
        def centered():
            assert w["d"] == 0, ("expected a centered flag in the tall plot", w["d"])
            on_peak()
        step("a centered triangle responds in the tall automatic layout", centered)

        # Keep the same scan. A shorter plot makes the triangles compete with peak labels.
        pg.mouse.move(2, 2)
        pg.set_viewport_size({"width": 1500, "height": 1080})
        frames(pg, 8)
        ready(pg)
        K = farthest()["k"]
        w = where()
        step("the pointer on the peak shows its triangle", on_peak)
        def walk():
            assert w["d"] > 3, ("the flag is not pushed aside in this scan", w["d"])
            for i in range(1, 13):       # the pointer goes from the peak to the triangle; every step the triangle is still the one shown
                x = w["a"]["x"] + (w["z"]["x"] - w["a"]["x"]) * i / 12
                pg.mouse.move(x, w["a"]["y"]); got = mk()
                assert got == K, (i, got, K)
        step("walking from the peak to its triangle keeps it, whatever peak is under the pointer on the way", walk)
        def grace():
            # a move out of the zone and back inside the same task: the triangle waits (no flicker on a diagonal path), then it goes after the delay
            pg.evaluate("(([x,y,ox,oy])=>{const t=" + TRIO + ";const cv=t.s1.cv,f=(a,b)=>cv.dispatchEvent(new MouseEvent('mousemove',{clientX:a,clientY:b,bubbles:true}));f(ox,oy);window.__kept=t.s1._mk;f(x,y);window.__back=t.s1._mk})",
                        [w["z"]["x"], w["z"]["y"], w["z"]["x"], w["z"]["y"] - 90])
            assert pg.evaluate("window.__kept") == K and pg.evaluate("window.__back") == K, (pg.evaluate("window.__kept"), pg.evaluate("window.__back"))
            pg.mouse.move(w["z"]["x"], w["z"]["y"] - 90)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._mk==null})()", 3000)
        step("a short trip out of the zone keeps the triangle, a stay drops it", grace)
        def tap():       # a finger: no hover before, the tap is a move on the triangle then a click
            pg.mouse.move(w["a"]["x"], w["a"]["y"] - 80); wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._mk==null})()", 3000)
            pg.evaluate("(([x,y])=>{const t=" + TRIO + ";t.s1.cv.dispatchEvent(new MouseEvent('mousemove',{clientX:x,clientY:y,bubbles:true}))})", [w["z"]["x"], w["z"]["y"]])
            assert mk() == K, (mk(), K)
        step("a tap on a triangle that is not shown shows it", tap)
        def iso():       # the isolation window of the chosen MS2: a thin guide at the full range, its true edges once zoomed in on it
            ok = pg.evaluate("(()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k);const s2=E.panels.find(p=>p.id===t.s1.duo);const j=D.idx.get(s2.sid);return D.lo[j]!=null?{lo:D.lo[j],hi:D.hi[j],full:t.s1._a.full}:null})()")
            assert ok, "the MS2 has no isolation window"
            pg.evaluate("(([a,b])=>{const t=" + TRIO + ";t.s1.zoom=[a,b];draw(t.s1)})", [ok["lo"] - 2, ok["hi"] + 2])
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._a.iso==='band'})()", 5000)
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.zoom=null;draw(t.s1)})()")
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._a.iso==='guide'})()", 5000)
        step("the isolation window is a thin guide at the full range and a band with its edges when zoomed", iso)
        def undo_product():
            pg.evaluate("""() => {
                const {s1} = """ + TRIO + """;
                const primary = () => E.panels.find(p => p.id === s1.duo);
                const check = (v, message) => { if (!v) throw new Error(message); };
                const old = primary();
                closePanelWithUndo(old);
                check(s1.duo == null && !E.panels.includes(old), "product still linked after close");
                check(HISTORY.undo(), "undo close");
                const restored = primary();
                check(restored && restored !== old && restored.dda === s1.id && restored.dock === s1.id && !restored.extra,
                      "the survey and the restored primary must link both ways");
                check(HISTORY.redo() && s1.duo == null && !E.panels.includes(restored), "redo must close the restored product");
                DDA.ensure(s1);
                const replacement = primary();
                check(replacement && HISTORY.undo(), "undo with a replacement");
                const extra = E.panels.find(p => p.dda === s1.id && p !== replacement);
                check(primary() === replacement && extra?.extra, "undo displaced the new primary");
                check(HISTORY.redo() && primary() === replacement && !E.panels.includes(extra), "redo detached the new primary");
            }""")
        step("undo and redo preserve the primary MS2 link even after a replacement", undo_product)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
