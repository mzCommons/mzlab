"""Clicks on a spectrum: a peak or its label copies the m/z as the label shows it («Copied!», label untouched); an MS2 mark wins over the peak under it."""
# covers: mzlab/web/peak-info.js, mzlab/web/dda.js, mzlab/web/dda-marcatori.js, mzlab/web/area-copia.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_spettro_clic.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + (str(e).strip().split("\n") or [""])[0][:240]))
D = synth("hrdda")
r = Run(port=8897, wd="/tmp/wdhr8")
TRIO = "(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full'),s1=E.panels.find(p=>p.type==='spec'&&p.link===c.id),s2=E.panels.find(p=>p.dda!=null);return {c,s1,s2}})()"
# the client position of the middle of the box of a label of panel `which` that `pred` (a JS arrow over the label and D) picks; null when none
def box(pg, which, pred):
    return pg.evaluate("(()=>{const t=" + TRIO + ";const p=t." + which + ";p.el.scrollIntoView({block:'center'});const D=DDA.ready(p.k);const r=p.cv.getBoundingClientRect();"
                       "const l=(p._a.lbls||[]).find(l=>(" + pred + ")(l,D));return l&&{x:r.left+l.x+l.w/2,y:r.top+l.y+l.h/2,m:l.m,fl:l.fl,nb:l.nb,ion:l.ion}})()")
try:
    with sync_playwright() as p:
        pg = r.page(p, permissions=["clipboard-read", "clipboard-write"])
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, "(()=>{try{const t=" + TRIO + ";return !!(t.s2&&t.s1._a&&t.s1._a.lbls)}catch(e){return false}})()", 60000)
        pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);await DDA.selectMs2(t.s2,D.sid[3])})()")
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid!=null&&!!t.s2._a&&t.s2._a.lbls.some(l=>l.m!=null)})()", 30000)
        def copy_label():
            st = pg.evaluate("(()=>{const t=" + TRIO + ";const p=t.s2;return JSON.stringify([p.lblOn||[],p.lblOff||[]])})()")
            b = box(pg, "s2", "l=>l.m!=null"); assert b, "no peak label in the MS2"
            n0 = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2._a.lbls.filter(l=>l.m!=null).length})()")
            pg.mouse.click(b["x"], b["y"]); wait_for_js(pg, "!!document.querySelector('.areacopied.show')", 5000)
            note = pg.evaluate("(()=>{const n=document.querySelector('.areacopied');return n&&n.classList.contains('show')?n.textContent:null})()")
            assert note == "Copied!", ("note", note, b)
            clip = pg.evaluate("navigator.clipboard.readText()"); dec = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2._a.dec})()")
            assert clip == "%.*f" % (dec, b["m"]), (clip, b["m"], dec)          # the text of the label, not more decimals
            wait_for_js(pg, "!document.querySelector('.areacopied.show')", 5000)      # gone after about a second
            assert not pg.evaluate("!!document.querySelector('.areacopied.show')")     # gone after about a second
            st2 = pg.evaluate("(()=>{const t=" + TRIO + ";const p=t.s2;return JSON.stringify([p.lblOn||[],p.lblOff||[]])})()")
            n1 = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2._a.lbls.filter(l=>l.m!=null).length})()")
            assert st == st2 and n0 == n1, (st, st2, n0, n1)                      # the label stays as it was
        step("a click on a label of the MS2 copies its m/z as shown, says «Copied!», and leaves the label alone", copy_label)
        def mark_wins():
            # the flags and the open triangles of the Full Scan: a click in the box of a mark opens the MS2 of THAT precursor, whatever peak is nearest
            b = box(pg, "s1", "(l,D)=>l.fl!=null"); assert b, "no flag"
            sid = pg.evaluate("(()=>{const t=" + TRIO + ";return DDA.ready(t.s1.k).sid[" + str(b["fl"]) + "]})()")
            pg.mouse.click(b["x"], b["y"])
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid==" + str(sid) + "})()", 15000)
            nb = box(pg, "s1", "l=>l.nb")
            if nb:
                ion = nb["ion"]; pg.mouse.click(nb["x"] + 13, nb["y"])      # the edge of the box, 13 px from the mark: still the mark, not a peak beside it
                wait_for_js(pg, "(()=>{const t=" + TRIO + ";return Math.abs(t.s2.ion-(" + str(ion) + "))<1e-6})()", 15000)
        step("an MS2 mark has the precedence over the peak under the pointer", mark_wins)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
