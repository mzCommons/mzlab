"""MS1-LIB-SEARCH: right click on a fragmented peak of a Full Scan -> «Search libraries…» of its MS2 in one step; grey with the reason while no library is loaded."""
# covers: mzlab/web/libreria.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ms1_cerca_libreria.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + " ".join(str(e).split())[:400]))
D = synth("hrdda")
r = Run(port=8898, wd="/tmp/wdms1lib")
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
        pg.evaluate(f"{S1}.el.scrollIntoView({{block:'center'}})")
        pg.evaluate("LIB.call('list')"); wait_for_js(pg, "LIB.hasLib()===false")
        def pt(flagged):
            return pg.evaluate(f"(()=>{{const s={S1};const r=s.cv.getBoundingClientRect(),l=s._a.lbls.find(b=>(b.fl!=null)==={str(flagged).lower()}&&b.peakX!=null);return {{x:r.left+l.peakX,y:r.top+s._a.H-M.b-30}}}})()")
        def menu_at(c):
            pg.mouse.move(c["x"] + 30, c["y"]); pg.mouse.move(c["x"], c["y"]); pg.mouse.click(c["x"], c["y"], button="right"); pg.wait_for_selector("#ctx"); wait_for_js(pg, "document.querySelectorAll('#ctx button, #ctx [role=menuitem]').length>2")
        def grey():
            menu_at(pt(True)); pg.keyboard.press("Escape")       # (a grey row sits under «More panel actions» when the menu is long: read the entry itself)
            it = pg.evaluate(f"(()=>{{const s={S1};const c={{view:'spec',p:s,a:s._a,m:s._pm,has:true,lab:'x'}};const i=AZIONI.forContext(c).find(x=>x!=='-'&&x.id==='spec.libMs1');return i&&{{dim:i.dim,tip:i.tip}}}})()")
            assert it and it["dim"] and "No library" in it["tip"], it
        step("no library loaded: the entry is grey, the reason is its tooltip", grey)
        def search():
            msp = "Name: Prova\nPrecursorMZ: 300.1\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 2\n100.0\t100\n200.0\t50\n"
            pg.evaluate("LIB.open()"); pg.wait_for_selector("#libdlg[open]")
            pg.set_input_files("#lib-file", {"name": "prova.msp", "mimeType": "text/plain", "buffer": msp.encode()}); wait_for_js(pg, "LIB.hasLib()===true")
            pg.click("#lib-x")
            menu_at(pt(True)); pg.click("#ctx >> text=Search libraries")
            wait_for_js(pg, "document.getElementById('libwhat')&&document.getElementById('libwhat').open")
        step("with a library: one click opens the result window of that MS2", search)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
