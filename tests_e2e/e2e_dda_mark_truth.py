"""MS2-MARK-TRUTH: what the MS2 marks of a Full Scan say is what a click opens.
An MS2 whose «selected ion» lies outside its isolation window is named by the isolated peak and the instrument ion is said beside it; a ▽ opens the scan closest in time;
the MS2 opened from another scan keeps a boxed ▽ on the Full Scan."""
# covers: mzlab/web/dda-marcatori.js, mzlab/web/dda.js, crates/mzlab-core/src/isolated_ion.rs
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load
step = steps = Steps()
FILE = ROOT / "mzlab" / "web" / "esempi" / "HRMS-10min.mzML"       # anonymous example: some of its MS2 carry an isotope away as «selected ion»
r = Run(port=8979, wd="/tmp/wdddamarktruth")
TRIO = "(()=>{const s1=E.panels.find(p=>p.type==='spec'&&p.duo!=null),s2=s1&&E.panels.find(p=>p.id===s1.duo);return {s1,s2}})()"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [FILE], 6000, 2)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._a&&t.s2&&DDA.ready(t.s1.k)})()", 60000); ready(pg)
        def named():
            res = pg.evaluate("(async()=>{const t=" + TRIO + ",D=await DDA.get(t.s1.k);const j=D.sid.findIndex((_,i)=>D.prec[i]!=null&&D.name[i]!==D.prec[i]);if(j<0)return null;await DDA.selectMs2(t.s2,D.sid[j]);return {name:D.name[j],ion:D.prec[j],lo:D.lo[j],hi:D.hi[j]}})()")
            assert res, "the example has no MS2 with the selected ion outside the window"
            assert res["lo"] - 0.02 <= res["name"] <= res["hi"] + 0.02, res
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2._scan&&t.s2._scan.lo!=null&&t.s2._a})()"); ready(pg)
            got = pg.evaluate("(v=>{const t=" + TRIO + ";DDA.caption(t.s2);return {title:t.s2.title,leg:t.s2.leg.textContent,out:I18N.t('dda.ionOutside',{mz:v.toFixed(4)})}})", res["ion"])
            assert f"{res['name']:.3f}" in got["title"] and f"{res['ion']:.3f}" not in got["title"], (res, got)
            assert got["out"] in got["leg"], got
        step("an MS2 is named by the isolated peak; the instrument ion is said beside it", named)
        # a Full Scan with a ▽ that stands for several MS2 whose first in time is not the closest
        FIND = """(async()=>{const t=%s,D=DDA.ready(t.s1.k);for(const sid of D.ms1.sid){const i=D.ms1pos.get(sid),rt=D.ms1.rt[i];
          await DDA.selectMs2(t.s2,D.sid[(D.byParent.get(sid)||[0])[0]]);if(!D.byParent.has(sid))continue;draw(t.s1);await new Promise(q=>setTimeout(q,150));
          const b=((t.s1._a&&t.s1._a.lbls)||[]).find(b=>b.nb&&b.nb.length>1&&Math.min(...b.nb)!==b.nb[0]&&!b.nb.some(j=>D.parent[j]===sid));
          if(b)return {rt,near:b.nb.map(j=>D.rt[j]),sid:D.sid[b.nb[0]],x:b.x+b.w/2,y:b.ty-4}}return null})()""" % TRIO
        found = {}
        def closest():
            res = pg.evaluate(FIND); assert res, "no ▽ with several scans in the example"
            found.update(res)
            d = [abs(v - res["rt"]) for v in res["near"]]
            assert d == sorted(d), res
        step("a ▽ lists its scans closest in time first", closest)
        def opens():
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.el.scrollIntoView({block:'center'});t.s1.mk=2;draw(t.s1)})()"); frames(pg, 4)
            box = pg.evaluate("(()=>{const t=" + TRIO + ";const r=t.s1.cv.getBoundingClientRect();return {x:r.left,y:r.top}})()")
            pg.mouse.move(box["x"] + found["x"], box["y"] + found["y"]); frames(pg, 4)
            pg.mouse.click(box["x"] + found["x"], box["y"] + found["y"])
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid===" + repr(found["sid"]) + "})()", 10000); ready(pg)
        step("a click on the ▽ opens the closest scan", opens)
        def marked():
            res = pg.evaluate("""(async()=>{const t=%s,D=DDA.ready(t.s1.k);t.s1.mk=0;const P=CanvasRenderingContext2D.prototype,o=P.strokeRect,c=t.s1.cv.getContext('2d');let n=0;
              P.strokeRect=function(x,y,w,h){ if(this===c&&w===16&&h===13)n++; return o.apply(this,arguments) };
              draw(t.s1);await new Promise(q=>setTimeout(q,300));P.strokeRect=o;const here=D.idx.get(t.s2.sid);
              return {boxes:n,drawn:t.s1._a.nearN,listed:t.s1._a.lbls.some(b=>b.nb&&b.nb.includes(here))}})()""" % TRIO)
            assert res["listed"] and res["drawn"] >= 1 and res["boxes"] == 1, res
        step("the MS2 shown from another scan keeps its ▽, boxed, with the markers off", marked)
finally:
    r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -- " + s))
bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
for e in bad: print("ERR", e)
sys.exit(1 if any(s != "ok" for _, s in steps) or bad else 0)
