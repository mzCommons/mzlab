"""Smoothing window of a chromatogram panel (smooth-punti.js, action panel.smoothN): 3 or 5 points from the panel menu, shown in the chip, kept in the session, the kernel of the engine (peak1d::smooth)."""
# covers: mzlab/web/smooth-punti.js, mzlab/web/grafici.js, mzlab/web/pbar.js, mzlab/web/provenienza.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
XP = "E.panels.find(p=>p.type==='xic')"
r = Run(port=8888, wd="/tmp/wd_smooth_punti")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); wait_for_js(pg, f"!!({XP}&&{XP}._a&&{XP}._a.sr&&{XP}._a.sr.length)")
        def pick(k):
            pg.evaluate(f"(()=>{{const p={XP};setActive(p);const e=AZIONI.forContext({{view:'xic',p,x:1,px:5,py:5,near:null}}).find(i=>i.id==='panel.smoothN');e.sub().find(r=>r.name===I18N.t('ctx.panel.smoothN.k',{{k:{k}}})).run()}})()")
            wait_for_js(pg, f"{XP}.smooth===({k}===3?true:{k})"); frames(pg, 3)
        def expect(k):
            # the 1-2-1 / 1-4-6-4-1 kernel written out again, edges renormalised like crates/mzlab-core/src/peak1d.rs
            return pg.evaluate("""(([k,sel])=>{const p=eval(sel),s=p._a.sr[0],w=k===3?[1,2,1]:[1,4,6,4,1],h=w.length>>1;
              const e=s.y.map((_,i)=>{let a=0,d=0;w.forEach((c,j)=>{const q=i+j-h;if(q>=0&&q<s.y.length){a+=c*s.y[q];d+=c}});return a/d});
              return Math.max(...e.map((v,i)=>Math.abs(v-s.ys[i])))})""", [k, XP])
        def w3():
            pick(3); wait_for_js(pg, f"{XP}._a.sr[0].ys!==undefined"); assert expect(3) < 1e-9
            assert "3 pts" in pg.inner_text(".pnl.xic .pdot[data-d=smooth]")
        step("3 points: kernel equals the engine's, chip says 3 pts", w3)
        def w5():
            pick(5); assert expect(5) < 1e-9
            assert "5 pts" in pg.inner_text(".pnl.xic .pdot[data-d=smooth]")
        step("5 points: same, chip says 5 pts", w5)
        def saved():
            assert pg.evaluate(f"JSON.stringify({XP}.smooth)") == "5"
        step("the window is part of the panel state (session)", saved)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
