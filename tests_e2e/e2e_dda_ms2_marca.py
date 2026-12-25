"""MS2 of a DDA trio: the mark is on the peak the instrument chose to fragment (the centre of its isolation window), with no text.
When the trailer's «selected ion» is an isotope away (monoisotopic m/z guessed 2 Da lower than the isolated peak), the mark still follows the window,
and the caption names the instrument ion as lying outside it."""
# covers: mzlab/web/dda-marcatori.js, mzlab/web/dda.js, mzlab/web/spettro.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_dda_ms2_marca.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("ddamarca")
r = Run(port=8978, wd="/tmp/wdddamarca")
TRIO = "(()=>{const s1=E.panels.find(p=>p.type==='spec'&&p.duo!=null),s2=s1&&E.panels.find(p=>p.id===s1.duo);return {s1,s2}})()"
SPY = """(()=>{
  const t=%s, p=t.s2, ctx=p.cv.getContext('2d'), P=CanvasRenderingContext2D.prototype;
  window._orig=[P.moveTo,P.fillText]; window._dash=[]; window._txt=[];
  const [mt,ft]=window._orig;
  P.moveTo=function(x,y){ if(this===ctx&&this.getLineDash().length) window._dash.push(x); return mt.apply(this,arguments) };
  P.fillText=function(s){ if(this===ctx) window._txt.push(String(s)); return ft.apply(this,arguments) };
  draw(p);
})()""" % TRIO
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._a&&t.s2&&DDA.ready(t.s1.k)})()", 60000); ready(pg)
        def mark():
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);const j=D.sid.findIndex((_,i)=>D.tgt[i]!=null&&D.lo[i]!=null);window._j=j;await DDA.selectMs2(t.s2,D.sid[j])})()"); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2._scan&&t.s2._scan.lo!=null&&t.s2._a})()")
            # the instrument ion two Da below the isolated peak, as the trailer of an Orbitrap reports it for an M+2 isolation
            pg.evaluate("(()=>{const t=" + TRIO + ",D=DDA.ready(t.s1.k),i=D.idx.get(t.s2.sid);t.s2.zoom=[D.tgt[i]-6,D.tgt[i]+6];D.prec[i]=D.tgt[i]-2;t.s2._scan.prec=D.prec[i]})()")
            pg.evaluate(SPY); wait_for_js(pg, "(()=>window._dash.length>0&&window._txt.includes('m/z'))()")          # the drawing is asynchronous: keep the spy until the mark and the axis title are drawn
            res = pg.evaluate("(()=>{const P=CanvasRenderingContext2D.prototype;[P.moveTo,P.fillText]=window._orig;const t=" + TRIO + ",D=DDA.ready(t.s1.k),i=D.idx.get(t.s2.sid),a=t.s2._a;const X=m=>M.l+(m-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r);return {dash:window._dash,txt:window._txt,at:X(D.tgt[i]),off:X(D.prec[i])}})()")
            print(res)
            assert any(abs(x - res["at"]) < 0.6 for x in res["dash"]), res
            assert not any(abs(x - res["off"]) < 0.6 for x in res["dash"]), res
            assert "precursor" not in res["txt"], res
        step("the mark sits on the isolated peak (window centre), not on the instrument's ion, and says no word", mark)
        def caption():
            pg.evaluate("(()=>{const t=" + TRIO + ";DDA.caption(t.s2)})()")
            leg = pg.evaluate("(()=>{const t=" + TRIO + ",D=DDA.ready(t.s1.k),i=D.idx.get(t.s2.sid);return {leg:t.s2.leg.textContent,w:I18N.t('dda.ionOutside',{mz:D.prec[i].toFixed(4)})}})()")
            assert leg["w"] in leg["leg"], leg
        step("the caption names the instrument ion when it lies outside the window", caption)
        def inside():
            pg.evaluate("(()=>{const t=" + TRIO + ",D=DDA.ready(t.s1.k),i=D.idx.get(t.s2.sid);D.prec[i]=D.tgt[i];t.s2._scan.prec=D.tgt[i];DDA.caption(t.s2)})()")
            leg = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2.leg.textContent})()")
            assert "(outside)" not in leg, leg
        step("an ion inside the window adds nothing to the caption", inside)
finally:
    r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -- " + s))
bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
for e in bad: print("ERR", e)
sys.exit(1 if any(s != "ok" for _, s in steps) or bad else 0)
