"""DDA-FLAG-LABEL: the numbered flag of an MS2 precursor never covers the m/z label of its peak, and its text is a box of the box above every panel (not cut by it)."""
# covers: mzlab/web/dda-marcatori.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_dda_bandiera.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("hrdda")
r = Run(port=8899, wd="/tmp/wdddaflag")
S1 = "E.panels.find(p=>p.type==='spec'&&p.level===1)"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, "E.panels.some(p=>p.type==='chrom'&&p.tab==='full'&&p._a&&p._tri)")
        pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full');c.ms2tri=true;draw(c);c.el.scrollIntoView({block:'center'})})()")
        wait_for_js(pg, "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')._a.tri&&E.panels.find(p=>p.type==='chrom'&&p.tab==='full')._a.tri.length")
        t = pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full');const tr=c._a.tri.filter(q=>q.rt>13.5&&q.rt<15)[0];const r=c.cv.getBoundingClientRect();return {x:r.left+tr.px,y:r.top+M.t+4}})()")
        pg.mouse.click(t["x"], t["y"]); wait_for_js(pg, f"(()=>{{const s={S1};return !!s._a&&s._a.lbls.some(b=>b.fl!=null)}})()")
        pg.evaluate(f"(()=>{{const s={S1};s.mk=2;draw(s);s.el.scrollIntoView({{block:'center'}})}})()")
        def no_overlap():
            v = pg.evaluate(f"(()=>{{const a={S1}._a;let bad=0;for(const f of a.flags)for(const l of a.lbls)if(l.m!=null&&f.px-9<l.x+l.w&&l.x<f.px+9&&f.py-23<l.y+l.h&&l.y<f.py)bad++;return {{n:a.flags.length,bad}}}})()")
            assert v["n"] >= 1 and v["bad"] == 0, v
        step("a flag over a tall peak does not cover the m/z label", no_overlap)
        def tip_top_layer():
            g = pg.evaluate(f"(()=>{{const s={S1};const r=s.cv.getBoundingClientRect(),l=s._a.lbls.find(b=>b.fl!=null);return {{x:r.left+l.x+l.w/2,y:r.top+l.y+10}}}})()")
            pg.mouse.move(g["x"] - 20, g["y"]); pg.mouse.move(g["x"], g["y"]); wait_for_js(pg, "!!document.getElementById('ddatip')&&!document.getElementById('ddatip').hidden")
            v = pg.evaluate("(()=>{const t=document.getElementById('ddatip');if(!t)return null;const r=t.getBoundingClientRect();return {hidden:t.hidden,parent:t.parentElement.tagName,pos:getComputedStyle(t).position,w:r.width,txt:t.textContent,inpnl:!!t.closest('.pnl'),vw:document.documentElement.clientWidth,right:r.right,h:r.height}})()")
            assert v and not v["hidden"] and v["parent"] == "BODY" and v["pos"] == "fixed" and not v["inpnl"] and "MS² 1 of" in v["txt"] and "lick" not in v["txt"] and v["h"] < 30 and v["right"] <= v["vw"], v
            assert pg.evaluate(f"{S1}.tip.hidden"), "the panel's own tip stays hidden"
            pg.mouse.move(2, 2); wait_for_js(pg, "document.getElementById('ddatip').hidden")
            assert pg.evaluate("document.getElementById('ddatip').hidden"), "leaving the flag hides the text"
        step("the flag text is a fixed box outside the panel and goes away with the pointer", tip_top_layer)
        def hover_peak():
            # Marker off: the pointer on a PEAK (not on the flag box, which may sit beside the label) shows the flag of that peak's precursor
            pg.evaluate(f"(()=>{{const s={S1};s.mk=false;draw(s)}})()"); wait_for_js(pg, f"{S1}._a.lbls.some(b=>b.fl!=null&&b.peakX!=null)")
            g = pg.evaluate(f"(()=>{{const s={S1};const r=s.cv.getBoundingClientRect(),l=s._a.lbls.find(b=>b.fl!=null);return {{fl:l.fl,x:r.left+l.peakX,y:r.top+s._a.H-M.b-30,off:Math.abs(l.peakX-(l.x+l.w/2))}}}})()")
            pg.mouse.move(g["x"] + 40, g["y"]); pg.mouse.move(g["x"], g["y"])
            wait_for_js(pg, f"{S1}._mk=={g['fl']}")
            pg.mouse.move(2, 2)
        step("marker off: the pointer on the peak picks that peak's precursor, even when its flag sits beside the label", hover_peak)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
