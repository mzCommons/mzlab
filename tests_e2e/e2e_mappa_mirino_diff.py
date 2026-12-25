"""Sight of the map with a file subtracted (two synthetic example files, B subtracted from A): at an RT the side plot holds the whole difference spectrum A − B
(every m/z, positive and negative; the sum of the differences is the difference of the sums), at an m/z the bottom plot holds the XIC A − B in time, and the TIC
A − B is read from the two TIC; the colours are the variables of the difference of the map (--diff-pos, --diff-neg); no supported-peak fill on a signed trace (#4766)."""
# covers: mzlab/web/mappa.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_add import click_add
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8902, wd="/tmp/wd_mirino_diff")
M = "E.panels.find(q=>q.type==='map')"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        ctx = b.new_context(locale="en-US", viewport={"width": 1280, "height": 950})
        ctx.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1')}catch(_){}")
        pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/")
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-30min.mzML")]); ready(pg)
        pg.click("#opbtn"); ready(pg)
        click_add(pg, "#np-map", "map"); ready(pg)
        pg.evaluate(f"(()=>{{const q={M};E.cur=E.files[1].k;q.k=E.files[1].k;q.corr='file';q.ref=E.files[0].k;ctl(q);draw(q)}})()"); ready(pg)
        wait_for_js(pg, f"!!({M} && {M}._a && {M}._a.ref && {M}.cv)")
        pg.evaluate(M + ".el.scrollIntoView({block:'start'})")
        pg.evaluate(M + ".cv.focus()"); pg.keyboard.press("m")
        c = pg.evaluate(f"(()=>{{const c={M}.cv.getBoundingClientRect();return [c.left,c.top,c.width,c.height]}})()")
        pg.mouse.move(c[0] + c[2] * .5, c[1] + c[3] * .5); pg.mouse.move(c[0] + c[2] * .52, c[1] + c[3] * .5)
        wait_for_js(pg, f"(()=>{{const s={M}._mz; return !!(s.shown && s.shown.sp && s.shown.xi && s.tic)}})()")
        def spectrum():
            sp = pg.evaluate(f"({{...{M}._mz.spec, mz: undefined, y: undefined, n: {M}._mz.spec.mz.length, sum: {M}._mz.spec.y.reduce((a, b) => a + b, 0), pos: {M}._mz.spec.y.filter(v => v > 0).length, neg: {M}._mz.spec.y.filter(v => v < 0).length}})")
            assert sp["signed"] and sp["n"] > 3, sp
            sa = pg.evaluate(f"(async()=>{{const m={M}, a=m._a, ax=await (await fetch('api/scan_axis?k='+a.f.k+'&level='+(a.f.lv||1))).json(), bx=await (await fetch('api/scan_axis?k='+a.ref.k+'&level='+(a.f.lv||1))).json(); const near=(r,t)=>r.reduce((b,v,i)=>Math.abs(v-t)<Math.abs(r[b]-t)?i:b,0); const t=m._mz.spec.rt; const get=async(k,i)=>(await (await fetch('api/spectra?k='+k+'&i0='+i+'&i1='+i+'&level='+(a.f.lv||1)+'&bin=0.1')).json()).scans[0].y.reduce((s,v)=>s+v,0); return await get(a.f.k, near(ax.rt,t)) - await get(a.ref.k, near(bx.rt,t))}})()")
            assert abs(sp["sum"] - sa) <= 1e-6 * max(1, abs(sa)), (sp["sum"], sa)              # the sum of A − B is the sum of A minus the sum of B
        step("the spectrum of the sight is the difference A − B of the two scans", spectrum)
        def xic():
            d = pg.evaluate(f"(()=>{{const s={M}._mz; return {{tr: s.xic.tr.length, tn: s.tic.rt.length, drawn: !!s.xc}}}})()")
            assert d["tr"] == 2 and d["tn"] > 10, d                                          # both XIC are asked, the difference is drawn from them; the TIC A − B exists
            assert pg.evaluate("getComputedStyle(document.documentElement).getPropertyValue('--diff-pos').trim()") != ""
        step("the XIC and the TIC differences are there", xic)
        def plots():
            assert pg.evaluate(f"!!{M}._mz.spec && !!{M}._mz.spec.signed"), "spectrum is difference A - B"
            leg = pg.evaluate(f"{M}.leg.textContent")
            assert leg.count("More in ") == 2 and "no difference" in leg, leg       # the two sides of A − B named by their files (legend of #4362)
        step("the difference A − B is shown on spectrum and legend", plots)
        def neutral():
            # #4766: a signed difference has no candidate method yet: it keeps its two colours and is never judged for supported peaks
            pg.evaluate("(()=>{const q=QUALITA;window.__cq=0;const o=q.candidates;q.candidates=function(){__cq++;return o.apply(this,arguments)}})()")
            pg.mouse.move(c[0] + c[2] * .4, c[1] + c[3] * .45); ready(pg); pg.mouse.move(c[0] + c[2] * .6, c[1] + c[3] * .55); ready(pg); frames(pg, 4)
            assert pg.evaluate("__cq") == 0, pg.evaluate("__cq")
        step("the XIC A − B stays neutral: no candidate is asked", neutral)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
