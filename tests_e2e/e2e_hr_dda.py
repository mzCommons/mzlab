"""B5: DDA trio: chromatogram, Full Scan (MS1) and MS2 one under the other, flags on the precursors, triangles, arrows in the MS2 panel."""
# covers: mzlab/web/spettro.js, mzlab/web/picchi.js, mzlab/web/dda.js, mzlab/web/dda-marcatori.js, mzlab/web/dda-elenco.js, mzlab/web/dda-naviga.js, mzlab/reader/profile.py, mzlab/web/layout.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_hr_dda.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("hrdda")
r = Run(port=8895, wd="/tmp/wdhr6")
TRIO = "(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full'),s1=E.panels.find(p=>p.type==='spec'&&p.link===c.id),s2=E.panels.find(p=>p.dda!=null);return {c,s1,s2}})()"
GEO = "(()=>{const t=" + TRIO + ";const g=p=>p&&[p.x,p.y,p.w,p.h];return [g(t.c),g(t.s1),g(t.s2)]})()"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        pg.wait_for_timeout(2500)
        def linked_titles():
            labels = pg.evaluate("""(()=>{const {s1,s2}=""" + TRIO + """;
                const title = s1.el.querySelector('.ttl');
                return [title.getAttribute('aria-label'), title.querySelector('sup')?.textContent,
                        s2.el.querySelector('.ttl').textContent, s2.title]})()""")
            assert labels[:2] == ["MS level 1", "1"], labels
            assert labels[2] == labels[3].replace("MS2", "MS²", 1), labels
        def layout():
            c, s1, s2 = pg.evaluate(GEO); print(c, s1, s2)
            assert s2 is not None, "no MS2 panel"
            linked_titles()
            assert s1[1] == c[1] + c[3], (c, s1)                           # Full Scan touches the chromatogram
            assert s1[0] == 0 and abs(s1[2] - c[2]) <= 2, (c, s1)          # MS1 has the whole width
            assert s2[0] == 0 and abs(s2[2] - c[2]) <= 2 and s2[1] >= s1[1] + s1[3], (c, s1, s2)       # MS2 under it, as wide
            assert pg.evaluate("document.querySelector('#dpanels').scrollHeight") > 0
        step("trio: c on top, MS1 under it at full width, MS2 under the MS1", layout)
        def narrow():
            pg.set_viewport_size({"width": 900, "height": 2200}); pg.wait_for_timeout(1500)
            c, s1, s2 = pg.evaluate(GEO); assert s2[1] >= s1[1] + s1[3] and s2[0] == 0, (s1, s2)           # under the Full Scan
            pg.set_viewport_size({"width": 1500, "height": 2200}); pg.wait_for_timeout(1500)
            c, s1, s2 = pg.evaluate(GEO); assert s2[1] >= s1[1] + s1[3] and s2[0] == 0, (s1, s2)
        step("narrow or wide, the MS2 stays under the Full Scan", narrow)
        def tri():
            pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full');if(!c.ms2tri){c.ms2tri=true;draw(c)}})()"); pg.wait_for_timeout(1000)
            t = pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full');c.el.scrollIntoView({block:'center'});const tr=c._a.tri.filter(q=>q.rt>13.5&&q.rt<15)[0];const r=c.cv.getBoundingClientRect();return {x:r.left+tr.px,y:r.top+M.t+4,sid:tr.sid,rt:tr.rt,n:c._a.tri.length}})()"); print(t)
            assert t["n"] > 50 and t["sid"] is not None
            pg.mouse.click(t["x"], t["y"]); pg.wait_for_timeout(2500)
            v = pg.evaluate("(()=>{const t=" + TRIO + ";return {sid:t.s2.sid,scan:t.s2._scan&&t.s2._scan.sid,parent:t.s2._scan&&t.s2._scan.parent,s1sid:t.s1._a&&t.s1._a.data[0].d.sid,title:t.s2.title,cap:t.s2.leg.textContent,cur:t.c.cur}})()"); print(v)
            assert v["sid"] == t["sid"] == v["scan"], v
            assert v["s1sid"] == v["parent"], v                              # s1 shows exactly the parent Full Scan
            assert v["title"].startswith("MS2 of ") and "HCD" in v["cap"] and "NCE 30" in v["cap"] and "isolation ±0.75" in v["cap"] and "parent" in v["cap"], v
            assert "eV" not in v["cap"], v                                    # Thermo: never eV
        step("a triangle on the chromatogram: s2 shows that MS2, s1 its parent Full Scan", tri)
        def window_band():
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const w=t.s2._win,a=t.s2._a;return {lo:w&&w.lo,hi:w&&w.hi,prec:w&&w.prec,x0:a.x0,x1:a.x1}})()")
            assert v["lo"] is not None and abs((v["hi"] - v["lo"]) / 2 - 0.75) < 1e-6, v          # the window of the scan: its precursor +-0.75
            assert v["lo"] <= v["prec"] <= v["hi"], v
            # outside the view (product-ion range ends below the precursor): the mark on the right edge
            ed = pg.evaluate("(()=>{const t="+TRIO+";const a=t.s2._a,w=t.s2._win,c=t.s2.cv,k=c.width/c.getBoundingClientRect().width,g=c.getContext('2d');const d=g.getImageData(Math.round((a.X(a.x1)-90)*k),Math.round((M.t+2)*k),Math.round(86*k),Math.round(12*k)).data;let n=0;for(let i=3;i<d.length;i+=4)if(d[i]>0)n++;return {out:w.lo>a.x1,n}})()")
            assert ed["out"] and ed["n"] > 0, ed
            pg.evaluate("(()=>{const t="+TRIO+";const w=t.s2._win;t.s2.zoom=[w.lo-20,w.hi+20];draw(t.s2)})()"); wait_for_js(pg, "(()=>{const t=" + TRIO + ";const a=t.s2._a;return !!a&&a.x0<=t.s2._win.lo+1e-6&&a.x1>=t.s2._win.hi})()")
            # the band is drawn (the zoom now holds the window; the whole range of a product-ion spectrum ends below the precursor): a pixel inside the window is tinted against one far outside it, on the same row
            px = pg.evaluate("(()=>{const t=" + TRIO + ";const w=t.s2._win,a=t.s2._a,c=t.s2.cv,k=c.width/c.getBoundingClientRect().width;const g=c.getContext('2d');const y=Math.round((M.t+6)*k);const at=m=>g.getImageData(Math.round(a.X(m)*k),y,1,1).data.join(',');return [at(w.lo+0.1),at(Math.min(w.hi+5,a.x1-0.1))]})()")
            assert px[0] != px[1], px
            assert "isolation" in pg.evaluate("I18N.t('spec.scanLine.win',{lo:1,hi:2})")
        step("the MS2 shows its isolation window as a band (lo-hi of the scan)", window_band)
        def flags():
            v = pg.evaluate("(()=>{const t=" + TRIO + ";return {n:t.s1._a.flags.length,lbl:t.s1._a.lbls.filter(l=>l.fl!=null).length,tip:t.s1._a.lbls.find(l=>l.fl!=null).tip}})()"); print(v)
            assert v["n"] >= 1 and v["lbl"] == v["n"] and "MS² 1 of " in v["tip"] and "lick" not in v["tip"] and "HCD" in v["tip"] and "NCE 30" in v["tip"], v
        step("flags ▼ over the precursors of the shown Full Scan, with hover text", flags)
        def flag_lens():
            # anywhere inside the box of a flag the lens shows its precursor, not the nearest peak (owner, 14 Dec; the rule: tests/test_xic_lente_flag.py)
            q = pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.el.scrollIntoView({block:'center'});UIP.xicLens=true;const l=t.s1._a.lbls.find(l=>l.fl!=null&&l.ion>=t.s1._a.x0&&l.ion<=t.s1._a.x1);return l&&{ion:l.ion}})()"); print(q)
            assert q, "no flag in view"
            pos = pg.evaluate("(()=>{const t=" + TRIO + ";const l=t.s1._a.lbls.find(l=>l.fl!=null&&l.ion===" + repr(q["ion"]) + ");const r=t.s1.cv.getBoundingClientRect();return {x:r.left+l.x+l.w-2,y:r.top+l.y+2}})()")
            pg.mouse.move(pos["x"] - 30, pos["y"] + 40); pg.mouse.move(pos["x"], pos["y"], steps=4)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return XICLENS.shown(t.s1)===" + repr(q["ion"]) + "})()", 15000)
            pg.mouse.move(5, 5)
        step("XIC lens over a precursor flag: the XIC of that precursor, at any x inside the flag", flag_lens)
        def flag_click():
            # a Full Scan with two MS2 of close precursors (412.1000 and 412.1364): choose the first, then click the second flag
            two = pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);for(const [par,kids] of D.byParent){{const k=kids.filter(i=>Math.abs(D.prec[i]-D.prec[kids[0]])<1);if(k.length>=2)return {par,first:D.sid[k[0]],second:D.sid[k[1]],rt:D.prt[k[0]]}}}return null})()"); print(two)
            assert two, "no Full Scan with 2 MS2"
            pg.evaluate("(async()=>{const t=" + TRIO + ";await DDA.selectMs2(t.s2," + str(two["first"]) + ")})()"); pg.wait_for_timeout(2000)
            pos = pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.el.scrollIntoView({block:'center'});const l=t.s1._a.lbls.filter(l=>l.fl!=null);const r=t.s1.cv.getBoundingClientRect();const D=DDA.ready(t.s1.k);const q=l.find(b=>D.sid[b.fl]==" + str(two["second"]) + ");return q&&{x:r.left+q.x+q.w/2,y:r.top+q.y+q.h/2}})()"); print(pos)
            assert pos, "second flag not visible"
            pg.mouse.click(pos["x"], pos["y"]); pg.wait_for_timeout(2000)
            sid = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2.sid})()"); assert sid == two["second"], (sid, two)
        step("click on a flag: s2 shows that MS2", flag_click)
        def arrows():
            before = pg.evaluate("(()=>{const t=" + TRIO + ";setActive(t.s2);return t.s2.sid})()")
            pg.keyboard.press("ArrowRight"); pg.wait_for_timeout(1500)
            after = pg.evaluate("(()=>{const t=" + TRIO + ";return [t.s2.sid,t.s1._a.data[0].d.sid,t.s2._scan.parent]})()"); print(before, after)
            assert after[0] > before and after[1] == after[2], (before, after)
            pg.keyboard.press("ArrowLeft"); pg.wait_for_timeout(1500)
            back = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2.sid})()"); assert back == before, (before, back)
        step("arrows in the MS2 panel: next / previous MS2; s1 follows the parent", arrows)
        def close_and_back():
            n0 = pg.evaluate("E.panels.length")
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s2.el.querySelector('.x').click()})()"); pg.wait_for_timeout(800)
            assert pg.evaluate("E.panels.find(p=>p.dda!=null)") is None and pg.evaluate("E.panels.length") == n0 - 1
            assert pg.evaluate("(()=>{const {s1}=" + TRIO + ";return s1.el.querySelector('.ttl').textContent})()") == "Spectrum"
            geo = pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full'),s1=E.panels.find(p=>p.link===c.id);return [c.y+c.h,s1.y,s1.w,hostWidth()]})()"); print(geo)
            assert geo[2] > geo[3] - 5, geo                                      # the Full Scan has the whole width again
            pos = pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full');c.el.scrollIntoView({block:'center'});const r=c.cv.getBoundingClientRect();return {x:r.left+300,y:r.top+150}})()")
            pg.mouse.click(pos["x"], pos["y"], button="right"); pg.wait_for_timeout(400)
            assert "Show MS2 under Full Scan" in pg.inner_text("#ctx")
            pg.click("#ctx >> text=Show MS2 under Full Scan"); pg.wait_for_timeout(2500)
            c, s1, s2 = pg.evaluate(GEO); print(c, s1, s2)
            assert s2 is not None and s2[1] >= s1[1] + s1[3] and s2[0] == 0, (s1, s2)
        step("close the MS2 panel, then «Show MS2 under Full Scan» in the right-click menu brings it back", close_and_back)
        def move_on_tablet():
            pg.evaluate("""() => { const {c,s1,s2} = """ + TRIO + """;
              window.__linked = {c,s1,s2};
              window.__plots = [c,s1,s2].map(p => [p.id,p.cv]);
              window.__extra = addPanel("chrom", {tab:c.tab, x:0, y:s2.y+s2.h+20, w:c.w, h:210, full:true});
              relayout();
            }""")
            try:
                for width, height, direction in [(820, 1180, 1), (1180, 820, -1)]:
                    pg.set_viewport_size({"width":width, "height":height})
                    wait_for_js(pg, "Math.abs((window.__linked).c.w-hostWidth()) < 3")
                    pg.evaluate("movePanel((window.__linked).c," + str(direction) + ")")
                    state = pg.evaluate("""() => { const {c,s1,s2} = window.__linked, other=window.__extra;
                      return {above:other.y+other.h<=c.y, below:other.y>=s2.y+s2.h,
                        linked:s1.link===c.id && s2.dda===s1.id && s1.duo===s2.id,
                        distinct:new Set([c.cv,s1.cv,s2.cv]).size===3,
                        same:[c,s1,s2].every((p,i)=>p.id===__plots[i][0] && p.cv===__plots[i][1] && p.cv.isConnected),
                        joined:c.y+c.h===s1.y && s1.y+s1.h===s2.y,
                        separate:!other.el.classList.contains("jt") && !other.el.classList.contains("jb")};
                    }""")
                    assert state.pop("above") == (direction == 1), state
                    assert state.pop("below") == (direction == -1), state
                    assert all(state.values()), state
            finally:
                pg.evaluate("closePanel(window.__extra); delete window.__extra; delete window.__plots; delete window.__linked")
                pg.set_viewport_size({"width":1500, "height":2200})
        step("the linked trio moves past an unrelated plot in both tablet orientations without replacing canvases", move_on_tablet)
        def reload():
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);await DDA.selectMs2(t.s2,D.sid[7])})()"); pg.wait_for_timeout(1500)
            selected = pg.evaluate("(" + TRIO + ").s2.sid")
            assert selected is not None
            saved(pg); pg.reload(); wait_for_js(pg, "typeof E !== 'undefined' && E.files.length > 0 && E.panels.length > 0", 90000); ready(pg)
            # the restored trio is laid out after ready(): wait for the geometry the asserts below check (a failure still ends in them)
            try: wait_for_js(pg, "(()=>{try{const t=" + TRIO + ";return !!t.s2&&t.s2.sid!=null&&t.s1.y===t.c.y+t.c.h&&t.s2.y>=t.s1.y+t.s1.h}catch(e){return false}})()", 20000)
            except Exception: pass
            c, s1, s2 = pg.evaluate(GEO); sid = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s2.sid})()"); print(c, s1, s2, sid)
            linked_titles()
            assert s2 and s1[1] == c[1] + c[3] and s2[1] >= s1[1] + s1[3] and sid == selected
        step("after a reload the trio and the chosen MS2 are back", reload)
    r.close()
    r = Run(port=8896, wd="/tmp/wdhr7")
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Fusion-t30.mzML"], 6000, 2); pg.wait_for_timeout(2500)
        def fusion():
            t = pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);await DDA.selectMs2(t.s2,D.sid[3]);return D.sid[3]})()"); pg.wait_for_timeout(2000)
            v = pg.evaluate("(()=>{const t=" + TRIO + ";return {cap:t.s2.leg.textContent,mz:t.s2._a.data[0].d.mz.slice(0,6),dec:t.s2._a.dec,title:t.s2.title}})()"); print(v)
            assert "CID" in v["cap"] and "NCE 35" in v["cap"] and "isolation ±1.5" in v["cap"] and v["dec"] == 2, v
            assert all(len(str(m).split(".")[1] if "." in str(m) else "") <= 3 for m in v["mz"]) and v["title"].startswith("MS2 of ") and len(v["title"].split(".")[1]) == 2, v
        step("Fusion (ion trap MS2): 2 decimals, CID, NCE 35, isolation ±1.5", fusion)
    r.close()
    r = Run(port=8897, wd="/tmp/wdhr8")
    ida = D / "C_IDA-t0.mzML"; ds.mixed_ida(ida, np.random.default_rng(1))
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [ida], 6000, 2); pg.wait_for_timeout(2500)
        def qqq_ida():
            t = pg.evaluate("(async()=>{const t=" + TRIO + ";if(!t.s2)return null;const D=await DDA.get(t.s1.k);await DDA.selectMs2(t.s2,D.sid[5]);return D.sid[5]})()"); pg.wait_for_timeout(2000)
            assert t is not None, "the IDA file of the QTRAP has no trio"
            v = pg.evaluate("(()=>{const t=" + TRIO + ";return {cap:t.s2.leg.textContent,hrp:t.s2._a.hrp,dec:t.s2._a.dec}})()"); print(v)
            assert "CE 25 eV" in v["cap"] and "NCE" not in v["cap"] and v["hrp"] is False and v["dec"] == 1, v
        step("QTRAP IDA file: the trio too, low resolution, CE in eV", qqq_ida)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
