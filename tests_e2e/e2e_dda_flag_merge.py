"""DDA-FLAGS-CLARITY: no flag (numbered ▼ or open ▽, isotopes included) is dropped or drawn over another one: close peaks get their flags in rows, the MS2 panel follows the Full Scan (first precursor of the scan on its own,
fixed once the user picks one) and carries the link chip of its Full Scan, and the empty text is generic."""
# covers: mzlab/web/dda-marcatori.js, mzlab/web/dda.js, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_dda_flag_merge.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("ddamerge")
r = Run(port=8979, wd="/tmp/wdddamerge")
TRIO = "(()=>{const s1=E.panels.find(p=>p.type==='spec'&&p.duo!=null),c=s1&&E.panels.find(p=>p.id===s1.link),s2=s1&&E.panels.find(p=>p.id===s1.duo);return {c,s1,s2}})()"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._a&&t.s2&&DDA.ready(t.s1.k)})()", 60000); ready(pg)
        pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.mk=2;t.c.el.scrollIntoView({block:'center'})})()")
        # the MS1 scans that started at least one MS2 (the first ones in time that have a different scan after them)
        parents = pg.evaluate("(()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k);return [...D.byParent.keys()].filter(s=>D.ms1pos.has(s)).slice(3,40).map(s=>({sid:s,rt:D.ms1.rt[D.ms1pos.get(s)],first:D.sid[D.byParent.get(s)[0]]}))})()")
        assert len(parents) >= 3, parents
        def goto(par):
            b = pg.evaluate("(rt=>{const t=" + TRIO + ";const a=t.c._a,r=t.c.cv.getBoundingClientRect();return {x:r.left+M.l+(rt-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r),y:r.top+a.H/2}})", par["rt"])
            pg.mouse.click(b["x"], b["y"]); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";const a=t.s1._a;return a&&a.data&&a.data[0]&&a.data[0].d&&a.data[0].d.scans===1&&Math.abs((E.panels.find(p=>p.id===t.s1.link).cur)-" + str(par["rt"]) + ")<0.2})()")
        def follows():
            goto(parents[0])
            sid = pg.evaluate("(()=>{const t=" + TRIO + ";const d=t.s1._a.data[0].d,D=DDA.ready(t.s1.k);return D.sid[D.byParent.get(d.sid)[0]]})()")
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid===" + str(sid) + "&&t.s2.auto===true})()")
            goto(parents[1])
            sid = pg.evaluate("(()=>{const t=" + TRIO + ";const d=t.s1._a.data[0].d,D=DDA.ready(t.s1.k);return D.sid[D.byParent.get(d.sid)[0]]})()")
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid===" + str(sid) + "&&t.s2.auto===true})()")
        step("the MS2 panel opens on the first precursor of the scan and follows the scan", follows)
        def emptied():
            HEAD = "(()=>{const t=" + TRIO + ";return [t.s2.el.querySelector('.ttl').textContent,t.s2.el.querySelector('.rtl').textContent]})()"
            t0 = pg.evaluate(HEAD); assert "of" in t0[0] and "min" in t0[1], t0
            bare = pg.evaluate("(()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k);return [...D.ms1pos.keys()].filter(s=>!D.byParent.has(s)).map(s=>({sid:s,rt:D.ms1.rt[D.ms1pos.get(s)]}))[0]})()")
            assert bare, "the file has an MS1 scan with no MS2"
            goto(bare); wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid==null})()"); ready(pg)
            t1 = pg.evaluate(HEAD); assert "of" not in t1[0] and t1[1] == "", ("no ion and no time of the MS2 that went", t1)
            goto(parents[1]); wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid!=null})()"); ready(pg); assert "min" in pg.evaluate(HEAD)[1]
        step("a scan with no MS2 empties the panel and its header", emptied)
        def fixed():
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k);const k=D.byParent.get(t.s1._a.data[0].d.sid);await DDA.selectMs2(t.s2,D.sid[k[k.length-1]])})()"); ready(pg)
            keep = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2.sid})()")
            assert pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2.auto})()") is False
            goto(parents[2]); wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._auto===" + str(parents[2]["sid"]) + "})()"); ready(pg)
            assert pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2.sid})()") == keep, "a picked MS2 stays when the scan changes"
        step("an MS2 picked by the user stays when the scan changes", fixed)
        def chip():
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const b=t.s2.el.querySelector('.ppair');return {tip:b&&b.getAttribute('aria-label'),want:I18N.t('dda.link.aria',{n:t.s1.num}),pair:t.s2.el.dataset.pair,pair1:t.s1.el.dataset.pair,n1:t.s1.el.querySelectorAll('.ppair').length}})()")
            print(v)
            assert v["tip"] == v["want"] and v["pair"] and v["pair"] == v["pair1"] and v["n1"] >= 1, v
            assert "fixed at its time" not in (v["tip"] or ""), v
        step("the MS2 panel shows the link chip of its Full Scan, not the broken chain", chip)
        def no_overlap():
            for par in parents[:6]:
                goto(par)
                v = pg.evaluate("(()=>{const t=" + TRIO + ";const L=t.s1._a.lbls.filter(b=>b.tx!=null);let bad=0;for(let i=0;i<L.length;i++)for(let j=i+1;j<L.length;j++)if(Math.abs(L[i].tx-L[j].tx)<12&&Math.abs(L[i].ty-L[j].ty)<9)bad++;const D=DDA.ready(t.s1.k),d0=t.s1._a.data[0].d;return {n:L.length,bad,markN:t.s1._a.markN,kids:(D.byParent.get(d0.sid)||[]).length}})()")
                assert v["bad"] == 0 and v["n"] == v["markN"], (par, v)       # every flag is there: the count of the engine equals the flags drawn
        step("flags of close peaks are drawn in rows, none dropped or overlapping", no_overlap)
        def text():
            t = pg.evaluate("I18N.t('dda.click')")
            assert t == "Click a ▼ precursor in an MS1 spectrum to see its MS²." and "Full Scan" not in t, t
        step("the empty-panel text is generic", text)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
