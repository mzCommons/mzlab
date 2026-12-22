"""Traces of the fragments of an MS2 spectrum (MS2-FRAGMENT-TRACES): the XIC button of the bar puts the chosen fragment in the XIC panel, over the scans of
that precursor only, under the MS1 trace of the precursor; a second fragment of the same precursor joins the panel. A DIA window has no precursor
ion: its fragments stand alone and the label names the window. The numbers are those of `raw ms2 xic --points` (same route)."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
sys.path.insert(0, str(ROOT / "tools"))
from synthetic_data_series import dia
import numpy as np
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_frag_traces.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
D = synth("fragt"); DIA = D.parent / "fragdia_tmp"; DIA.mkdir(parents=True, exist_ok=True)
dia(DIA / "D_DIA-t0.mzML", np.random.default_rng(67))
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
        step("STATO.verifica() is empty", lambda: (lambda v: v and (_ for _ in ()).throw(AssertionError(v)))(pg.evaluate("typeof STATO!=='undefined'&&STATO.verifica?STATO.verifica():[]")))
finally: r.close()
errs = [e for e in r.errs if e[0] != "console.warning"]
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
print("BROWSER ERRORS", len(errs), errs[:5]); sys.exit(1 if bad or errs else 0)
