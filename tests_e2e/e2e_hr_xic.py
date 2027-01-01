"""B4: XIC with the tolerance of the profile (5 ppm for the Orbitrap), the unit window for the QqQ, and the switch «off»."""
# covers: mzlab/web/visualizza.js, mzlab/web/hr.js, mzlab/web/explore.js, mzlab/reader/profile.py
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("hrxic")
r = Run(port=8894, wd="/tmp/wdhr5")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        K = pg.evaluate("E.files.find(f=>f.file==='HR_DDA-Exploris-t30.mzML#MS1').k")
        T0 = None                                                 # the ion trace of the first XIC, kept for the low-resolution session at the end
        def via_dialog(txt):
            pg.evaluate("openXic(null,{})"); pg.wait_for_timeout(400)
            pg.fill("#xic-mz", txt); pg.wait_for_timeout(400)
            summ = pg.inner_text("#xic-sum")
            pg.click("#xic-go"); ready(pg)
            return summ, pg.evaluate("E.panels.filter(p=>p.type==='xic').pop().id")
        def series(pid):
            pg.wait_for_function(f"(()=>{{const p=E.panels.find(q=>q.id=={pid});return p&&p._a&&p._a.sr&&p._a.sr.length}})()", timeout=20000)
            return pg.evaluate(f"(()=>{{const p=E.panels.find(q=>q.id=={pid});return p._a.sr.map(s=>{{const n=s.y.length;let b=0;s.y.forEach((v,i)=>{{if(v>s.y[b])b=i}});const at=t=>{{let j=0;s.x.forEach((v,i)=>{{if(Math.abs(v-t)<Math.abs(s.x[j]-t))j=i}});return Math.max(...s.y.slice(Math.max(0,j-2),j+3))}};return {{k:s.k,rt:s.x[b],max:s.y[b],at9:at(9.0),at12:at(12.0)}}}})}})()")
        def isobars():
            sm, pid = via_dialog("305.0702"); print(sm)
            assert "ppm" in sm and "305.0702" in sm, sm               # high resolution window only (a QqQ file cannot be open together)
            tr = pg.evaluate(f"E.panels.find(q=>q.id=={pid}).traces[0]"); assert tr["ion"] and abs(tr["mz"] - 305.0702) < 1e-6 and "± 5 ppm" in tr["label"], tr
            s = {x["k"]: x for x in series(pid)}; print(s)
            ex = s[K]; assert abs(ex["rt"] - 9.0) < 0.15 and ex["at9"] > 1e6 and ex["at12"] < 1e4, ex           # the isobar at 12.0 min is not in the window
            _, pid2 = via_dialog("305.1066")
            s2 = {x["k"]: x for x in series(pid2)}[K]; print(s2)
            assert abs(s2["rt"] - 12.0) < 0.15 and s2["at12"] > 1e6 and s2["at9"] < 1e4, s2
        step("XIC 305.0702 gives the peak at 9.0 min only; 305.1066 the peak at 12.0 min only", isobars)
        def hr_args():
            global T0
            pid = pg.evaluate("E.panels.filter(p=>p.type==='xic')[0].id")
            T0 = pg.evaluate(f"E.panels.find(q=>q.id=={pid}).traces[0]")
            a = pg.evaluate(f"(()=>{{const p=E.panels.find(q=>q.id=={pid}),t=p.traces[0];return HR.xicArgs(E.files[{K}],t,p)}})()"); print(a)
            assert abs(a[1] - 305.0702 * 5e-6) < 1e-7, a                      # Orbitrap: 5 ppm
        step("the Orbitrap file uses its ppm tolerance", hr_args)
        def direct():
            pid = pg.evaluate("(()=>{const p=xicDirect(412.1364);return p.id})()"); pg.wait_for_timeout(1500)
            tr = pg.evaluate(f"E.panels.find(q=>q.id=={pid}).traces[0]"); print(tr)
            assert tr["ion"] and tr["label"] == "m/z 412.1364 ± 5 ppm", tr
            assert pg.evaluate(f"xicName(E.panels.find(q=>q.id=={pid}))") == "m/z 412.1364 ± 5 ppm"
        step("click on a centroid: XIC centred on it, named «m/z 412.1364 ± 5 ppm»", direct)
        def xicbin_same():
            for args in ([K, 305.0702, 305.0702 * 5e-6, 1], [K, 412.1364, 0.01, 1]):
                bad = pg.evaluate('async ([k, mz, tol, lv]) => {\n  const a = (await J(`api/xic?k=${k}&mz=${mz}&tol=${tol}&level=${lv}`)).traces[0], b = (await xicBin(`api/xicbin?k=${k}&mz=${mz}&tol=${tol}&level=${lv}`)).traces[0];\n  if (a.rt.length !== b.rt.length || a.rt.length < 100) return `length ${a.rt.length} against ${b.rt.length}`;\n  for (let i = 0; i < a.rt.length; i++) if (!Object.is(a.rt[i], b.rt[i]) || !Object.is(a.y[i], b.y[i])) return `differs at ${i}: ${a.rt[i]},${a.y[i]} against ${b.rt[i]},${b.y[i]}`;\n  return Math.max(...b.y) > 0 ? "" : "empty trace";\n}', args); assert bad == "" or args[1] == 412.1364 and bad == "empty trace", bad
        step("api/xicbin gives the numbers of api/xic, element by element (Object.is), HR", xicbin_same)
        def edit_edges():
            pid = pg.evaluate("E.panels.filter(p=>p.type==='xic').pop().id")
            pg.evaluate(f"(()=>{{const p=E.panels.find(q=>q.id=={pid});ctl(p)}})()")
            assert pg.evaluate(f"(()=>{{const p=E.panels.find(q=>q.id=={pid});return [p.el.querySelectorAll('[data-o=xlo],[data-o=xhi]').length,!!p.el.querySelector('.xlab'),p.el.querySelector('.ttl').textContent.split('412.1364').length]}})()") == [0, False, 2], "HR header: the m/z once, in the title"
            # m/z and interval live in «Display options» of that chromatogram
            def item(i): return f"DISP.items.chrom.find(x=>x.id==='{i}')"
            pg.evaluate(f"(()=>{{const p=E.panels.find(q=>q.id=={pid});{item('xtol')}.set(p,'3')}})()"); pg.wait_for_timeout(500)
            t = pg.evaluate(f"E.panels.find(q=>q.id=={pid}).traces[0]"); assert t["ion"] and t["ppm"] == 3 and t["label"].endswith("\u00b1 3 ppm"), t
            pg.evaluate(f"(()=>{{const p=E.panels.find(q=>q.id=={pid});{item('xunit')}.set(p,'da')}})()"); pg.wait_for_timeout(500)
            t = pg.evaluate(f"E.panels.find(q=>q.id=={pid}).traces[0]"); assert abs(t["wda"] - 412.1364 * 3e-6) < 2e-5 and "ppm" not in t["label"], t
            pg.evaluate(f"(()=>{{const p=E.panels.find(q=>q.id=={pid});{item('xmz')}.set(p,'412.1370')}})()"); pg.wait_for_timeout(500)
            t = pg.evaluate(f"E.panels.find(q=>q.id=={pid}).traces[0]"); assert abs(t["mz"] - 412.137) < 1e-6, t
            assert pg.evaluate(f"E.panels.find(q=>q.id=={pid}).el.querySelector('.ttl').textContent").count("412.1370") == 1
        step("HR XIC: the header names the m/z once; m/z and interval (ppm / Da) in Display options", edit_edges)
        def no_switch():
            assert pg.evaluate("UIP.hr === undefined && !HR.on") and not pg.evaluate("!!document.querySelector('#uip-hr')")
            pid = pg.evaluate("E.panels.filter(p=>p.type==='xic')[0].id")
            s = {x["k"]: x for x in series(pid)}[K]; print(s)
            assert s["at9"] < 1e4 or s["at12"] < 1e4, s                          # the ppm window is the only way: the two isobars are never in one window
        step("no «High resolution» switch any more: a high-resolution file is always read in ppm", no_switch)
        def reload():
            saved(pg); pg.reload(); pg.wait_for_function("typeof E!=='undefined'&&E.panels.some(p=>p.type==='xic'&&p.traces&&p.traces.length)", timeout=90000); ready(pg)
            tr = pg.evaluate("E.panels.filter(p=>p.type==='xic')[0].traces[0]"); print(tr)
            assert tr["ion"] and abs(tr["mz"] - 305.0702) < 1e-6, tr
        step("an ion trace comes back after a reload", reload)
        def windows():
            last = "E.panels.filter(p=>p.type==='xic'&&p.traces[0].ion).pop()"
            def kept():
                return pg.evaluate(f"(()=>{{const p={last},t=p.traces[0];return [t.label,HR.xicArgs(E.files[{K}],t,p)[1]]}})()")
            def again():
                saved(pg); pg.reload(); pg.wait_for_function("typeof E!=='undefined'&&E.panels.some(p=>p.type==='xic'&&p.traces&&p.traces.length)", timeout=90000); ready(pg)
            pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mdf:[0.05,0.15],mzr:[200,800],mz:0.05,ion:false,label:'MDF'}]})"); ready(pg)
            for unit, value, end in (("ppm", "9", "\u00b1 9 ppm"), ("da", "0.0123", "\u00b1 0.0123 Da")):
                pg.evaluate(f"(()=>{{const p={last};DISP.items.chrom.find(x=>x.id==='xunit').set(p,'{unit}');DISP.items.chrom.find(x=>x.id==='xtol').set(p,'{value}')}})()"); ready(pg)
                want = kept(); assert want[0].endswith(end), want
                again(); got = kept(); assert got == want, ("saved", got, want)
                # a work saved by an older version has no window in the record: the title names it
                pg.evaluate(f"(()=>{{window.savedWins=()=>undefined;const t={last}.traces[0];delete t.ppm;delete t.wda;delete t.wins}})()")
                again(); got = kept(); assert got == want, ("from the title", got, want)
            # a trace left at the default keeps the window each file read it with when the work was saved
            first = "E.panels.filter(p=>p.type==='xic')[0].traces[0]"
            pg.evaluate(f"(()=>{{const t={first};delete t.ppm;delete t.wda;t.wins={{[E.files[{K}].file]:7}}}})()"); again()
            got = pg.evaluate(f"HR.xicArgs(E.files[{K}],{first},{{}})[1]"); assert abs(got - 305.0702 * 7e-6) < 1e-9, got
            assert pg.evaluate("E.panels.some(p=>(p.traces||[]).some(t=>t.mdf&&t.mdf[1]===0.15&&t.mzr[1]===800))"), "the mass-defect trace lost its filter"
            # saved by an older version it has no filter: nothing is drawn (never a line of zeros) and the title says so
            mdf = "E.panels.find(p=>p.traces&&p.traces.some(t=>t.mdf||t.lost))"
            pg.evaluate(f"(()=>{{const t={mdf}.traces[0];delete t.mdf;delete t.mzr;t.label='MDF 0.05-0.15'}})()")
            for _ in range(2):
                again()
                got = pg.evaluate(f"[{mdf}.traces[0].label,((({mdf}._a||{{}}).sr)||[]).length,{mdf}.el.textContent]")
                assert got[0] == "MDF 0.05-0.15: mass defect range was not saved, set it again" and got[1] == 0 and "set it again" in got[2], got[:2]
        step("a window chosen by hand (ppm or Da) and a mass-defect filter survive a reload, also from a work saved without them", windows)
        def lr_session():
            pg.evaluate("fetch('api/new',{method:'POST',body:JSON.stringify({fresh:true})})"); pg.reload(); pg.wait_for_timeout(1500)
            load(pg, [D / "B_FullMass-t0.mzML"], 4000, 1)
            a = pg.evaluate("(t=>HR.xicArgs(E.files[0],t,{tab:E.tab,tol:0.5}))(%s)" % __import__("json").dumps(T0)); print(a)
            assert abs(a[0] - 305.3) < 1e-6 and abs(a[1] - 0.5) < 1e-6, a     # QqQ: the unit window [304.8, 305.8]
        step("a QqQ file (its own session) keeps the unit window", lr_session)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
