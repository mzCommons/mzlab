"""H6: the isotope simulation of a high-resolution spectrum takes the resolving power into account: the fine structure of M+2 is ONE peak at R 27 000 (m/z 319) and separates at high R;
the M+1/M ratio of the formula; the menu entry sets R."""
# covers: mzlab/web/hr.js, mzlab/web/banco.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("hriso")
r = Run(port=8972, wd="/tmp/wd_hriso")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1400})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        N = "QQQRef.ionCounts('C13H24N4O3S','[M+H]+').n"
        FINE = f"(await HR.isoFine({N},1))"                          # asked of the engine (api/isotope_fine)
        merged = lambda R: f"(await HR.isoFine({N},1,0.1,HR.fwhmFn({{R:{R}}})))"
        def counts():
            n = lambda R, lo, hi: pg.evaluate(f"(async()=>{merged(R)}.filter(r=>r.mz>{lo}&&r.mz<{hi}).length)()")
            fine = pg.evaluate(f"(async()=>{FINE}.filter(r=>r.mz>318.6&&r.mz<319.4).length)()")
            assert fine >= 3, fine                                    # M+2 has 34S, 13C2, 18O (and more): several exact masses
            a = n(35000, 318.6, 319.4); assert a == 1, a             # R200 35000 -> about 27 700 at m/z 319: one peak
            b = n(300000, 318.6, 319.4); assert b >= 3, b            # at R 240 000 and more they separate
            assert n(70000, 318.6, 319.4) == 2                        # 34S and 13C2, 11 mDa apart, stay two peaks whatever lies between them
            assert pg.evaluate(f"(async()=>{merged(0)}.length==={FINE}.length)()")      # no width: whole fine structure
        step("M+2 of C13H25N4O3S: one peak at R 27 000 (m/z 319), separated at high resolution", counts)
        def ratio():
            v = pg.evaluate(f"(async()=>{{const m={merged(10000)};return m[1].rel/m[0].rel}})()")
            assert abs(v - 0.167) < 0.01, v
        step("M+1/M of the simulated ion is 0.167", ratio)
        def menu():
            sp = pg.evaluate("(()=>{const s=E.panels.find(q=>q.type==='spec'&&q._a&&q._a.hrp);return s?s.id:null})()"); assert sp is not None
            pg.evaluate(f"(()=>{{const s=E.panels.find(q=>q.id=={sp});s.iso={{formula:'C13H24N4O3S',ad:'[M+H]+'}};s.zoom=[314,325];draw(s)}})()")
            pg.evaluate(f"E.panels.find(q=>q.id=={sp}).el.scrollIntoView({{block:'center'}})")
            # The asynchronous fit redraws the panel after the first paint.
            pg.wait_for_function("""id => {
                const text = E.panels.find(q => q.id === id)?.el.innerText || "";
                return text.includes("theoretical") && text.includes("R ");
            }""", arg=sp, timeout=10000)
            leg = pg.evaluate(f"E.panels.find(q=>q.id=={sp}).el.innerText"); assert "theoretical" in leg and "R " in leg, leg[-300:]
        step("the legend of the simulation says the resolving power used", menu)
        def charges():
            sp = pg.evaluate("(()=>{const s=E.panels.find(q=>q.type==='spec'&&q._a&&q._a.hrp);return s?s.id:null})()"); assert sp is not None
            pg.evaluate(f"(()=>{{const s=E.panels.find(q=>q.id=={sp});s.iso={{formula:'C60H90N12O14',ad:'[M+H]+',cd:{{z0:3,hw:2}}}};s._isoFit=null;draw(s)}})()")
            # one engine answer per charge state of the distribution, no simulation of hr.js
            pg.wait_for_function("id => (E.panels.find(q => q.id === id)._isoFit?.val || []).length > 2", arg=sp, timeout=15000)
            v = pg.evaluate(f"(()=>{{const s=E.panels.find(q=>q.id=={sp});return {{ads:s._isoFit.val.map(x=>x.ad),z:s._isoFit.val.map(x=>x.fit.z),hrp:typeof HR.drawIso}}}})()")
            assert "[M+3H]3+" in v["ads"] and "[M+H]+" in v["ads"] and 3 in v["z"], v
            assert v["hrp"] == "undefined", v
        step("a charge distribution is drawn by the engine, one request per charge state", charges)
        def curve():
            v = pg.evaluate("(async()=>{const i=QQQRef.ionCounts('C13H24N4O3S','[M+H]+');const w=HR.fwhmFn({fw:{mode:'da',v:0.01}}),pat=await HR.isoFine(i.n,i.z,0.1,w);const c=HR.isoCurve(pat,w,10);const mx=Math.max(...c.y);const k=c.y.indexOf(mx);return {mx,mz:c.x[k],n:c.x.length,top:pat.reduce((a,b)=>b.rel>a.rel?b:a).mz,w10:HR.WDEF['10']}})()")
            assert abs(v["mx"] - 100) < 1e-6 and abs(v["mz"] - v["top"]) < 0.005 and v["n"] > 100, v
            assert abs(v["w10"] - 1.8227) < 1e-3
        step("Gaussian profile: maximum 100 on the most intense peak", curve)
        def replace():
            result = pg.evaluate("""async () => {
                const call = LIB.call, requests = [];
                LIB.call = async (name, args) => {
                    if (name === 'isoSimulate') requests.push(JSON.parse(args.request));
                    return call(name, args);
                };
                try {
                    const iso = {formula: 'C6H12O6', ad: '[M+H]+', style: 'profilo', pts: 6,
                        adds: [{ad:'[M+H]+', c:100}, {ad:'[M+Na]+', c:35}]};
                    const f = {res2:30000};
                    const profile = await HR.isoAsSpectrum({iso, level:2}, f, {mz:[11,22], y:[12,420]});
                    const expected = await HR.isoPat(iso, HR.fwhmFn(iso, f, 2));
                    const sticks = await HR.isoAsSpectrum({iso:{...iso, R:0, cd:{z0:2, hw:1}}}, f, {y:[]});
                    return [requests, profile.mode, Math.max(...profile.py), sticks.mode, Math.max(...sticks.y),
                        expected.length === profile.mz.length && expected.every((r,i) =>
                            Math.abs(r.mz-profile.mz[i]) < 1e-8 && Math.abs(4.2*r.rel-profile.y[i]) < 1e-7)];
                } finally { LIB.call = call; }
            }""")
            requests, mode, peak, fallback, height, same = result
            base = {"formula": "C6H12O6", "adducts": [{"name": "[M+H]+", "percent": 100}, {"name": "[M+Na]+", "percent": 35}]}
            assert requests == [dict(base, scale=420, profile_points=6, r200=30000),
                                dict(base, scale=1e6, charges={"center": 2, "width": 1})], requests
            assert mode == "profile" and abs(peak - 420) < 1e-7 and same, result
            assert fallback == "centroid" and abs(height - 1e6) < 1e-7, result
        step("Replace sends only synthetic settings and scale, preserving weighted peaks", replace)
        def ui():
            pg.evaluate("BARRA.setTab('iso')")
            pg.fill("#hri-f", "C13H24N4O3S"); pg.select_option("#hri-st", "profilo"); pg.fill("#hri-r", "60000")
            n0 = pg.evaluate("E.panels.length")
            pg.click("#hri-new"); pg.wait_for_function(f"E.panels.length=={n0}+1 && !!E.panels[{n0}].iso", timeout=15000)
            q = pg.evaluate("(()=>{const s=E.panels[E.panels.length-1];return {t:s.type,st:s.iso.style,R:s.iso.R,only:s.iso.only}})()")
            assert q == {"t": "spec", "st": "profilo", "R": 60000, "only": False}, q
            pg.click("#hri-rep"); pg.wait_for_function("E.panels.some(s => s.type === 'spec' && s.iso?.only)", timeout=15000)
            q = pg.evaluate("(()=>{const s=E.panels.find(q=>q.type==='spec'&&q.iso&&q.iso.only);return s?s.id:null})()"); assert q is not None
            pg.select_option("#hri-rm", "ppm"); pg.fill("#hri-r", "5"); pg.click("#hri-go"); pg.wait_for_function("E.panels.some(s => s.type === 'spec' && !s.iso?.only && s.iso?.fw?.mode === 'ppm')", timeout=15000)
            fw = pg.evaluate("(()=>{const s=E.panels.find(q=>q.type==='spec'&&q.iso&&!q.iso.only&&q.iso.fw);return s&&s.iso.fw})()"); assert fw == {"mode": "ppm", "v": 5}, fw
        step("tab Isotopes: New cell, Replace, width in ppm", ui)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
