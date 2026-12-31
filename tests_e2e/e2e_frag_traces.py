"""Traces of the fragments of an MS2 spectrum (MS2-FRAGMENT-TRACES): the XIC button of the bar puts the chosen fragment in the XIC panel, over the scans of
that precursor only, under the MS1 trace of the precursor; a second fragment of the same precursor joins the panel. A DIA window has no precursor
ion: its fragments stand alone and the label names the window. The numbers are those of `raw ms2 xic --points` (same route). The scans of an MSe file have
no precursor at all: the trace is in those of their MS2 channel, one for each activation, with the numbers of `trace xic --id`."""
# covers: mzlab/web/xic-spettro.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
sys.path.insert(0, str(ROOT / "tools"))
from synthetic_data_series import dia
import numpy as np
import waters_mzml
step = steps = Steps()
D = synth("fragt"); DIA = D.parent / "fragdia_tmp"; DIA.mkdir(parents=True, exist_ok=True)
dia(DIA / "D_DIA-t0.mzML", np.random.default_rng(67))
def mse(path, acts):
    """An invented MSe file: no isolation window, the MS2 scans take turns at the activations."""
    head, *rows = waters_mzml.text(False, every=5).split("<spectrum index"); n = 0
    for i, row in enumerate(rows):
        if "<precursorList" in row:
            a, b = row.index("<isolationWindow>"), row.index("</isolationWindow>") + len("</isolationWindow>")
            cv = {"cid": waters_mzml.cv("MS:1000133", "collision-induced dissociation"), "hcd": waters_mzml.cv("MS:1000422", "beam-type collision-induced dissociation")}
            rows[i] = (row[:a] + row[b:]).replace("<activation>", "<activation>" + cv[acts[n % len(acts)]])
            n += 1
    path.write_text("<spectrum index".join([head, *rows]), encoding="utf-8")
MSE = D.parent / "fragmse_tmp"; MSE.mkdir(parents=True, exist_ok=True); mse(MSE / "one.mzML", ["hcd"]); mse(MSE / "two.mzML", ["cid", "hcd"])
S1 = "E.panels.find(p=>p.type==='spec'&&p.duo!=null)"; S2 = f"E.panels.find(p=>p.id===({S1}||{{}}).duo)"; X = "E.panels.find(p=>p.type==='xic')"
TR = f"(({X})||{{traces:[]}}).traces.map(t=>({{mz:t.mz,w:t.w??null,label:t.label,ch:t.channel||null}}))"
def open_ms2(pg, f, wait=6000):
    load(pg, [f], wait)
    wait_for_js(pg, f"(()=>{{const s={S1};return s&&{S2}&&DDA.ready(s.k)}})()", 60000); ready(pg)
    # the MS2 with most scans of one precursor
    pg.evaluate(f"(async()=>{{const D=await DDA.get({S1}.k),n=new Map();D.prec.forEach(v=>n.set(v,(n.get(v)||0)+1));const b=[...n].sort((a,b)=>b[1]-a[1])[0][0];await DDA.selectMs2({S2},D.sid[D.prec.indexOf(b)])}})()"); ready(pg)
    wait_for_js(pg, f"(()=>{{const p={S2};return !!p._a&&p._a.data[0].d.mz.length>0&&(p._a.lbls||[]).filter(l=>l.m).length>1}})()", 20000)
def fragment(pg, i):
    """Choose the labelled fragment i, press the XIC button of the bar and wait for its trace."""
    m = pg.evaluate(f"{S2}._a.lbls.filter(l=>l.m)[{i}].m")
    pg.evaluate(f"(()=>{{const p={S2};setActive(p);XICBTN.commit(p,{m})}})()"); ready(pg)
    wait_for_js(pg, f"(()=>{{const x={X};return !!x&&!!x._a&&x._a.sr.some(s=>Math.abs(x.traces.find(t=>t.channel&&s.key.endsWith('|'+t.mz))?.mz-{m})<1e-3)&&x._a.sr.length===x.traces.length}})()", 20000)
    return m
SAME = """async i=>{const x=E.panels.find(p=>p.type==='xic'),t=x.traces[i],s=x._a.sr.find(s=>s.key.endsWith('|'+t.mz));
    const j=await (await fetch(`api/rawms2?k=0&op=xic&points=1&rt=0,100000&precursor=${t.channel.slice(4)}&product=${t.mz}&da=${t.w}`)).json(),y=j.points.y.flat();
    const eq=(a,b)=>a.length===b.length&&a.every((v,k)=>Math.abs(v-b[k])<=1e-6*Math.max(1,Math.abs(b[k])));
    return {n:s.x.length,max:Math.max(...y),rt:eq([...s.x],j.points.rt),y:eq([...s.y],y),ion:j.ion}}"""
r = Run(port=8994, wd="/tmp/wdfragt")
try:
    with sync_playwright() as p:
        pg = r.page(p); open_ms2(pg, D / "HR_DDA-Exploris-t30.mzML")
        def button():
            pg.evaluate(f"setActive({S2})"); frames(pg, 4)
            u = pg.evaluate(f"XICBTN.ui({S2})"); assert u["vis"] and not u["off"], u
        step("DDA: the MS2 of one precursor has the XIC button, on", button)
        def first():
            m = fragment(pg, 0); t = pg.evaluate(TR); print(t)
            assert len(t) == 2 and t[0]["ch"] is None, "the MS1 trace of the precursor comes first"
            assert abs(t[1]["mz"] - m) < 1e-3 and t[1]["ch"].startswith("ms2:") and ">" in t[1]["label"], t
        step("DDA: the trace of the fragment stands under the one of its precursor", first)
        def rows():
            v = pg.evaluate(f"(()=>{{const x={X},a=x._a;return {{stk:a.stk,top:a.sr.map(s=>a.U(s,Math.max(...s.ys))-s.off),box:!!x.el.querySelector('.xb-info')}}}})()"); print(v)
            assert v["stk"] and all(abs(t - 0.92) < 1e-6 for t in v["top"]), "each trace fills its own row, however weak the fragment is"
            assert not v["box"], "no box over the rows"
        step("DDA: precursor and fragment have a row each, to their own maximum", rows)
        def second():
            fragment(pg, 1); t = pg.evaluate(TR)
            assert len(t) == 3 and t[1]["ch"] == t[2]["ch"] and pg.evaluate("E.panels.filter(p=>p.type==='xic').length") == 1, t
        step("DDA: a second fragment of the same precursor joins the panel", second)
        def same():
            for i in (1, 2):
                v = pg.evaluate(SAME, i); print(v); assert v["rt"] and v["y"] and v["max"] > 0 and v["n"] > 3, v
        step("DDA: the points drawn are those of the route of `raw ms2 xic --points`", same)
        def undo():
            pg.keyboard.press("Control+z"); ready(pg); wait_for_js(pg, f"{X}.traces.length===2")
            pg.keyboard.press("Control+y"); ready(pg); wait_for_js(pg, f"{X}.traces.length===3&&{X}._a.sr.length===3")
        step("undo takes the last fragment away, redo brings it back with its points", undo)
        def other():
            pg.evaluate(f"(async()=>{{const D=await DDA.get({S1}.k),a=+{X}.traces[1].channel.slice(4);const j=D.prec.findIndex(v=>v&&Math.abs(v-a)>1);await DDA.selectMs2({S2},D.sid[j])}})()"); ready(pg)
            wait_for_js(pg, f"(({S2}._a.lbls)||[]).filter(l=>l.m).length>0"); old = pg.evaluate(TR)[1]["ch"]
            fragment(pg, 0); t = [q for q in pg.evaluate(TR) if q["ch"]]
            assert len(t) == 1 and t[0]["ch"] != old, t
        step("DDA: a fragment of another precursor starts the panel again", other)
        pg2 = r.page(p); open_ms2(pg2, DIA / "D_DIA-t0.mzML")
        def window():
            fragment(pg2, 0); t = pg2.evaluate(TR); print(t)
            assert len(t) == 1 and "–" in t[0]["label"], "a window has no MS1 trace and its label names it"
            v = pg2.evaluate(SAME, 0); assert v["rt"] and v["y"] and v["max"] > 0 and v["ion"] is None, v
        step("DIA: the fragment of a window stands alone, with the numbers of the route", window)
        def channel(name, acts):
            pg3 = r.page(p); load(pg3, [MSE / name], 6000); pg3.evaluate("setTab('ms2')"); ready(pg3)
            s2 = "E.panels.find(p=>p.tab==='ms2'&&p.type==='spec')"
            wait_for_js(pg3, f"(({s2}?._a?.lbls)||[]).some(l=>l.m)&&!XICBTN.ui({s2}).off", 30000)
            for e in acts:
                pg3.evaluate(f"(async()=>{{const p={s2},f=p._a.data[0].f,c=(await CANALI.canali(f.k)).channels.find(c=>c.group.split('|')[3]==='{e}'),t=await CANALI.traccia(f.k,c);p.r0=t.rt[3]-1e-4;p.r1=t.rt[3]+1e-4;await draw(p)}})()"); ready(pg3)
                wait_for_js(pg3, f"!XICBTN.ui({s2}).off", 20000)
                m = pg3.evaluate(f"{s2}._a.lbls.find(l=>l.m).m"); pg3.evaluate(f"void xicDirect({m},{s2})"); ready(pg3)      # the path of the right click
                wait_for_js(pg3, f"({X}?._a?.sr||[]).length===1&&{X}.traces[0].channel?.split('|')[3]==='{e}'", 20000)
                v = pg3.evaluate(f"""async()=>{{const x={X},t=x.traces[0],s=x._a.sr[0],c=(await CANALI.canali(s.k)).channels.find(c=>'ms2:'+c.group===t.channel);
                    const j=await (await fetch(`api/xic?k=${{s.k}}&mz=${{t.mz}}&tol=${{t.w}}&channel=${{encodeURIComponent(c.id)}}`)).json(),q=j.traces?j.traces[0]:j;
                    return {{label:t.label,n:s.x.length,scans:c.n_points,same:q.rt.length===s.x.length&&q.y.every((y,i)=>Math.abs(y-s.y[i])<=1e-6*Math.max(1,y)),max:Math.max(...s.y)}}}}"""); print(v)
                assert v["same"] and v["max"] > 0 and v["n"] == v["scans"] == 40 // len(acts) and e.upper() in v["label"], v
            pg3.evaluate(f"(()=>{{const p={s2};p.r0=0.2;p.r1=1.2;return draw(p)}})()"); ready(pg3)
            assert pg3.evaluate(f"XICBTN.ui({s2}).off") is (len(acts) > 1), "scans of two channels summed together have no single channel"
            pg3.close()
        step("MSe: no precursor, the fragment is traced in the MS2 channel", lambda: channel("one.mzML", ["hcd"]))
        step("MSe with two activations: the trace keeps the scans of the one shown", lambda: channel("two.mzML", ["cid", "hcd"]))
        step("STATO.verifica() is empty", lambda: (lambda v: v and (_ for _ in ()).throw(AssertionError(v)))(pg.evaluate("typeof STATO!=='undefined'&&STATO.verifica?STATO.verifica():[]")))
finally: r.close()
errs = [e for e in r.errs if e[0] != "console.warning"]
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
print("BROWSER ERRORS", len(errs), errs[:5]); sys.exit(1 if bad or errs else 0)
