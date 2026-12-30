"""DDA trio, the ways to an MS2: the Full Scan reached with the arrows keeps its scan id (markers and «open the MS2» work while walking),
the MS2 panel reads its scans from the file of the Full Scan above it (two DDA files open), the markers of a second DDA file appear without a reload,
an empty MS2 panel says why it is empty (precursors outside the m/z zoom, averaged Full Scan), with the same words for the screen reader,
the «N MS²» button of the Full Scan (one scan and an average: the count of the engine, the list with the keyboard) and the flags of an averaged Full Scan,
‹ › on the MS2 panel (the MS2 of the same precursor, Shift = in time) and ← → from an empty panel starting at the chromatogram cursor,
a click on a peak (its MS2, or the closest in time) and the «▲ MS²» switch of the chromatogram."""
# covers: mzlab/web/dda.js, crates/mzlab-core/src/ddafinestra.rs, mzlab/web/dda-marcatori.js, mzlab/web/dda-elenco.js, mzlab/web/dda-naviga.js, mzlab/web/app-data-toolbar.css
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("ddavie")
r = Run(port=8977, wd="/tmp/wdddavie")
TRIO = "(()=>{const s1=E.panels.find(p=>p.type==='spec'&&p.duo!=null),c=s1&&E.panels.find(p=>p.id===s1.link),s2=s1&&E.panels.find(p=>p.id===s1.duo);return {c,s1,s2}})()"
def tw(pg, who, id):
    """the button `id` of the trio panel `who` (s1, c, s2) in #pbar (it shows the selected panel only); waits until the button is shown"""
    pg.evaluate("(()=>{const t=" + TRIO + f";setActive(t.{who})}})()")
    wait_for_js(pg, "(()=>{const t=" + TRIO + f";return E.active===t.{who}&&!!document.querySelector('#pbar [data-a={id}]:not([hidden])')}})()")
    return pg.locator(f"#pbar [data-a='{id}']:not([hidden])").first
D0 = "(()=>{const t=" + TRIO + ";const a=t.s1._a;return a&&a.data&&a.data[0]&&a.data[0].d})()"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML", D / "HR_DDA-Fusion-t30.mzML"], 6000, 4)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._a&&t.s2&&DDA.ready(t.s1.k)})()", 60000); ready(pg)
        def arrows():
            pg.evaluate("(()=>{const t=" + TRIO + ";t.c.el.scrollIntoView({block:'center'})})()")
            b = pg.evaluate("(()=>{const t=" + TRIO + ";const a=t.c._a,r=t.c.cv.getBoundingClientRect();return {x:r.left+M.l+(t.c.cur-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r),y:r.top+a.H/2}})()")
            pg.mouse.click(b["x"], b["y"]); ready(pg)
            for _ in range(3):
                pg.keyboard.press("ArrowRight"); ready(pg)
            wait_for_js(pg, "(()=>{const d=" + D0 + ";return d&&d.scans===1})()")
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const d=" + D0 + ",D=DDA.ready(t.s1.k);return {sid:d.sid,want:D.ms1.sid[D.ms1.rt.findIndex(x=>Math.abs(x-t.c.cur)<1e-6)],markN:t.s1._a.markN}})()"); print(v)
            assert v["sid"] is not None and v["sid"] == v["want"], v
            assert v["markN"] is not None, v
        step("arrows on the chromatogram: the Full Scan keeps its scan id, the DDA markers are computed", arrows)
        WHY = "(()=>{const t=" + TRIO + ";return {why:t.s2._why,say:t.s2._say,sr:TDATI_P.text(t.s2)}})()"
        xy = lambda rt: pg.evaluate("(rt=>{const t=" + TRIO + ";const a=t.c._a,r=t.c.cv.getBoundingClientRect();return {x:r.left+M.l+(rt-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r),y:r.top+a.H/2}})", rt)
        def reasons():
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);const j=D.sid.findIndex((_,i)=>D.parent[i]!=null&&(D.byParent.get(D.parent[i])||[]).length>1);await DDA.selectMs2(t.s2,D.sid[j]);window._kids=D.byParent.get(D.parent[j]).map(i=>D.tgt[i]??D.prec[i])})()"); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2._scan&&t.s1._a&&t.s1._a.flags&&t.s1._a.flags.length>0})()")
            pg.evaluate("(()=>{const t=" + TRIO + ";const m=Math.max(..._kids);t.s1.zoom=[m+5,m+6];t.s2.sid=null;t.s2.ion=null;t.s2.avg=null;draw(t.s1);draw(t.s2)})()"); ready(pg)
            want = pg.evaluate("I18N.t('dda.why.zoom',{n:_kids.length})")
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2._why===" + json.dumps(want) + "})()")
            v = pg.evaluate(WHY); print(v)
            assert v["why"] == want and v["say"] == want and v["sr"] == want, (v, want)
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.zoom=null;draw(t.s1)})()"); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2._why===I18N.t('dda.click')})()")
            pg.evaluate("(()=>{const t=" + TRIO + ";t.c.el.scrollIntoView({block:'center'})})()")
            a, b = xy(8.0), xy(8.4)                     # a few MS1 scans in the middle of the run, a drag wider than the click slop
            pg.mouse.move(a["x"], a["y"]); pg.mouse.down(); pg.mouse.move(b["x"], b["y"], steps=5); pg.mouse.up(); ready(pg)
            wait_for_js(pg, "(()=>{const d=" + D0 + ";return d&&d.scans>1})()")
            n = pg.evaluate("(()=>{const d=" + D0 + ";return d.scans})()")
            head = pg.evaluate("n=>I18N.t('dda.why.avg0',{n}).split(':')[0]", n)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return (t.s2._why||'').startsWith(" + json.dumps(head) + ")})()")
            v = pg.evaluate(WHY); print(v)
            assert v["say"] == v["why"] and v["sr"] == v["why"], v
            c = xy(8.2); pg.mouse.click(c["x"], c["y"]); ready(pg)          # back to one scan for the next step
            wait_for_js(pg, "(()=>{const d=" + D0 + ";return d&&d.scans===1})()")
        step("empty MS2 panel: the reason (outside the m/z zoom, averaged Full Scan), the same words for the screen reader", reasons)
        BTN = "(()=>{const t=" + TRIO + ";const b=E.active===t.s1&&document.querySelector('#pbar [data-a=\"ddaw\"]:not([hidden])');return b&&{txt:b.textContent,dis:b.getAttribute('aria-disabled'),w:t.s1._dw}})()"
        def button():
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);const j=D.sid.findIndex((_,i)=>D.parent[i]!=null&&(D.byParent.get(D.parent[i])||[]).length>1);await DDA.selectMs2(t.s2,D.sid[j]);window._kn=D.byParent.get(D.parent[j]).length;t.s2.sid=null;t.s2.ion=null;t.s2.avg=null;draw(t.s2)})()"); ready(pg)
            tw(pg, "s1", "ddaw")
            wait_for_js(pg, "(()=>{const v=" + BTN + ";return v&&v.w&&v.txt===I18N.t('dda.win.btn',{n:_kn})&&v.dis==='false'})()")
            tw(pg, "s1", "ddaw").focus(); pg.keyboard.press("Enter")
            wait_for_js(pg, "(()=>{const l=document.querySelector('.dw-pop[role=listbox]');return l&&document.activeElement===l&&l.querySelectorAll('[role=option]').length>0})()")
            pg.keyboard.press("End"); pg.keyboard.press("Enter"); ready(pg)
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const g=t.s1._dw.groups;return {sid:t.s2.sid,want:g[g.length-1].sid,pop:!!document.querySelector('.dw-pop'),focus:document.activeElement&&document.activeElement.dataset.a}})()"); print(v)
            assert v["sid"] in v["want"] and not v["pop"] and v["focus"] == "ddaw", v
            a, b = xy(8.0), xy(8.4)
            pg.mouse.move(a["x"], a["y"]); pg.mouse.down(); pg.mouse.move(b["x"], b["y"], steps=5); pg.mouse.up(); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";const d=" + D0 + ";return d&&d.scans>1&&t.s1._dw&&t.s1._a.flags.length>0})()")
            tw(pg, "s1", "ddaw")   # the drag on the chromatogram selected it: the bar shows the spectrum again
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k),w=t.s1._dw;let m=0;D.ms1.sid.forEach((s,i)=>{if(D.ms1.rt[i]>=Math.min(t.s1.r0,t.s1.r1)-1e-4&&D.ms1.rt[i]<=Math.max(t.s1.r0,t.s1.r1)+1e-4)m+=(D.byParent.get(s)||[]).length});const b=document.querySelector('#pbar [data-a=\"ddaw\"]');return {n:w.n,m,txt:b.textContent,f:t.s1._a.flags[0],r:t.s1.cv.getBoundingClientRect().toJSON()}})()"); print(v)
            assert v["n"] == v["m"] and v["txt"] == pg.evaluate("n=>I18N.t('dda.win.btn',{n})", v["n"]), v
            pg.mouse.click(v["r"]["x"] + v["f"]["px"], v["r"]["y"] + v["f"]["py"] - 8); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid!=null&&t.s2._scan})()")
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const d=" + D0 + ";return {scans:d.scans,sid:t.s2.sid,j:DDA.ready(t.s1.k).sid[t.s1._a.flags[0].j]}})()"); print(v)
            assert v["scans"] > 1 and v["sid"] == v["j"], v
            c = xy(8.2); pg.mouse.click(c["x"], c["y"]); ready(pg)
            wait_for_js(pg, "(()=>{const d=" + D0 + ";return d&&d.scans===1})()")
        step("«N MS²» button: the count of the engine, the list with the keyboard; flags on an averaged Full Scan, a click keeps the average", button)
        def bar_list():
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);const j=D.sid.findIndex((_,i)=>D.parent[i]!=null&&(D.byParent.get(D.parent[i])||[]).length>1);await DDA.selectMs2(t.s2,D.sid[j]);window._kids=D.byParent.get(D.parent[j]).map(i=>D.tgt[i]??D.prec[i])})()"); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._dw&&t.s1._dw.n>0&&t.s1._dw.n===window._kn})()", 30000)
            pg.evaluate("(()=>{const t=" + TRIO + ";setActive(t.s1)})()")
            B = "#pbar [data-a=ddaw]:not([hidden])"
            wait_for_js(pg, f"(()=>{{const t={TRIO};return E.active===t.s1&&!!document.querySelector('{B}')}})()", 30000)
            assert pg.evaluate(f"document.querySelector('{B}').closest('.tbg').dataset.pg") == "x", "the DDA list is in Extract"
            assert pg.evaluate("(()=>{const t=" + TRIO + ";return !t.s1.el.querySelector('[data-a=ddaw]')})()"), "the header has no DDA button: the bar is the only holder"
            pg.locator(B).click()
            wait_for_js(pg, "(()=>{const l=document.querySelector('.dw-pop[role=listbox]');return l&&document.activeElement===l})()")
            got = pg.evaluate("(()=>{const t=" + TRIO + ";const q=t.s1.el.getBoundingClientRect(),o=t.s1.el.querySelector('.dw-pop').getBoundingClientRect(),h=t.s1.el.querySelector('.hd').getBoundingClientRect();return {top:o.top-h.bottom,left:o.left-q.left,right:q.right-o.right,bar:document.querySelector('#pbar [data-a=ddaw]').getAttribute('aria-expanded')}})()")
            assert got["top"] >= 0 and got["left"] >= 0 and got["right"] >= 0 and got["bar"] == "true", got
            pg.keyboard.press("Escape")
            wait_for_js(pg, f"!document.querySelector('.dw-pop') && document.activeElement===document.querySelector('{B}')")
            assert pg.evaluate("[...document.querySelectorAll('[data-a=ddaw]')].every(b=>b.getAttribute('aria-expanded')==='false')")
        step("«N MS²» is in the bar's Extract group (not in the header), the list opens under the panel header, Esc returns to the bar button, aria-expanded on it", bar_list)
        NAV = "(()=>{const t=" + TRIO + ";const g=t.s2.el.querySelector('.ddanav');return g&&{n:g.querySelector('.ddann').textContent,prev:g.querySelector('[data-a=\"ddaprev\"]').getAttribute('aria-disabled'),sid:t.s2.sid}})()"
        def nav():
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k),f=E.files[t.s1.k];let l=[];for(let i=0;i<D.sid.length;i++){if(D.prec[i]==null)continue;const tl=DDA._in.tolOf(f,D.prec[i]),q=[];for(let j=0;j<D.sid.length;j++)if(D.prec[j]!=null&&Math.abs(D.prec[j]-D.prec[i])<=tl)q.push(j);if(q.length>l.length)l=q}window._nv=l.map(i=>D.sid[i]);window._nx=D.sid[l[0]+1];await DDA.selectMs2(t.s2,D.sid[l[0]],{zoom:false})})()"); ready(pg)
            N = pg.evaluate("_nv.length"); assert N > 1, N
            wait_for_js(pg, "(()=>{const v=" + NAV + ";return v&&v.n==='1/" + str(N) + "'&&v.prev==='true'})()")
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s2.el.scrollIntoView({block:'center'})})()")
            pg.locator(".ddanav [data-a='ddanext']").first.focus()
            pg.keyboard.press("Shift+Tab")
            assert pg.locator(".ddanav [data-a='ddaprev']").first.evaluate("""b => {
                const s = getComputedStyle(b);
                return b.matches('[aria-disabled=true]:focus-visible') && s.opacity === '1' &&
                    s.outlineStyle === 'solid' && parseFloat(s.outlineWidth) >= 2 && parseFloat(s.outlineOffset) < 0;
            }"""), "The unavailable previous arrow needs an opaque inset focus ring"
            assert pg.evaluate(NAV + ".sid === _nv[0]")
            pg.locator(".ddanav [data-a='ddanext']").first.click(); ready(pg)
            wait_for_js(pg, "(()=>{const v=" + NAV + ";return v&&v.sid===_nv[1]&&v.n==='2/" + str(N) + "'})()")
            pg.locator(".ddanav [data-a='ddaprev']").first.focus(); pg.keyboard.press("Space"); ready(pg)
            wait_for_js(pg, "(()=>{const v=" + NAV + ";return v&&v.sid===_nv[0]&&v.n==='1/" + str(N) + "'})()")
            pg.locator(".ddanav [data-a='ddanext']").first.click(modifiers=["Shift"]); ready(pg)
            wait_for_js(pg, "(()=>{const v=" + NAV + ";return v&&v.sid===_nx})()")
            for d in (1, -1):                       # an empty panel: the walk starts at the chromatogram cursor, not at the start of the file
                v = pg.evaluate("(async d=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k),cur=D.rt[Math.floor(D.rt.length/2)]+1e-3;t.s2.sid=null;t.s2.ion=null;t.s2.avg=null;t.c.cur=cur;await DDA.step(t.s2,d);const want=d>0?D.rt.findIndex(r=>r>=cur):D.rt.length-1-[...D.rt].reverse().findIndex(r=>r<=cur);return {sid:t.s2.sid,want:D.sid[want],cur}})", d); print(v)
                assert v["sid"] == v["want"], v
        step("‹ › of the MS2 panel: the MS2 of the same precursor (i/N), Shift = next in time; ← → from an empty panel start at the cursor", nav)
        PX = "(m=>{const t=" + TRIO + ";const a=t.s1._a,r=t.s1.cv.getBoundingClientRect();return {x:r.left+M.l+(m-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r),y:r.top+a.H-M.b-4}})"
        def peak():
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);const j=D.sid.findIndex((_,i)=>D.parent[i]!=null&&(D.byParent.get(D.parent[i])||[]).length>1);await DDA.selectMs2(t.s2,D.sid[j]);window._pk=D.byParent.get(D.parent[j]).map(i=>D.sid[i]);window._pm=D.tgt[j]??D.prec[j];t.s2.sid=null;t.s2.ion=null;t.s2.avg=null;t.s1.zoom=[_pm-5,_pm+5];draw(t.s1);draw(t.s2)})()"); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._a&&t.s1._a.flags&&t.s1._a.flags.length>0&&t.s1._a.x0<=_pm&&t.s1._a.x1>=_pm})()")
            w = pg.evaluate("(()=>{const t=" + TRIO + ";return t.s1._a.lbls.filter(l=>l.fl!=null||l.nb).map(l=>[l.w,l.h])})()"); assert w and all(a >= 24 and b >= 24 for a, b in w), w
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.el.scrollIntoView({block:'center'})})()")
            c = pg.evaluate(PX, pg.evaluate("_pm")); pg.mouse.click(c["x"], c["y"]); ready(pg)          # on the peak, far below its flag
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid!=null&&_pk.includes(t.s2.sid)&&t.s2.ion==null})()")
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.zoom=null;draw(t.s1)})()")
            pg.evaluate("(()=>{const t=" + TRIO + ";t.c.el.scrollIntoView({block:'center'})})()")
            b = pg.evaluate("(()=>{const t=" + TRIO + ";const a=t.c._a,r=t.c.cv.getBoundingClientRect();return {x:r.left+M.l+(t.c.cur-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r),y:r.top+a.H/2}})()")
            pg.mouse.click(b["x"], b["y"]); ready(pg)
            for _ in range(80):                                   # walk to a Full Scan whose peaks were fragmented only in nearby scans (▽, dynamic exclusion)
                if pg.evaluate("(()=>{const t=" + TRIO + ";const d=" + D0 + ",a=t.s1._a;return d&&d.scans===1&&a.flags.length===0&&a.lbls.some(l=>l.nb)})()"): break
                pg.keyboard.press("ArrowRight"); ready(pg)
            nb = pg.evaluate("(()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k),l=t.s1._a.lbls.find(l=>l.nb);t.s2.sid=null;t.s2.ion=null;t.s2.avg=null;draw(t.s2);return {sid:D.sid[l.nb[0]],m:l.ion,n:t.s1._a.flags.length}})()"); print(nb)
            assert nb["n"] == 0, nb
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.el.scrollIntoView({block:'center'})})()")
            c = pg.evaluate(PX, nb["m"]); pg.mouse.click(c["x"], c["y"]); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid===" + json.dumps(nb["sid"]) + "&&t.s2.ion!=null})()")
            v = pg.evaluate("(()=>{const q=document.querySelector('#qnote');return q&&!q.hidden?q.textContent:''})()"); print(v)
            assert v.startswith(pg.evaluate("I18N.t('dda.peak.near',{d:'X'}).split('X')[0]")), v
            pg.evaluate("(()=>{const t=" + TRIO + ";t.s2.ion=null;t.c.el.scrollIntoView({block:'center'})})()")
            T = "(()=>{const t=" + TRIO + ";const b=E.active===t.c&&document.querySelector('#pbar [data-a=\"ms2tri\"]');return b&&{p:b.getAttribute('aria-pressed'),n:(t.c._a.tri||[]).length,w:b.getBoundingClientRect().width,h:b.getBoundingClientRect().height}})()"
            tw(pg, "c", "ms2tri")     # the bar shows the tools of the selected panel
            wait_for_js(pg, "(()=>{const v=" + T + ";return v&&v.p==='false'})()")
            tw(pg, "c", "ms2tri").click(); ready(pg)
            wait_for_js(pg, "(()=>{const v=" + T + ";return v&&v.p==='true'&&v.n>0})()")
            v = pg.evaluate(T); print(v); assert v["w"] >= 24 and v["h"] >= 24, v
            tw(pg, "c", "ms2tri").focus(); pg.keyboard.press("Enter"); ready(pg)
            wait_for_js(pg, "(()=>{const v=" + T + ";return v&&v.p==='false'&&v.n===0})()")
        step("a click on a peak: its MS2 (own scan, else the closest in time with a note); 24 px flag boxes; «▲ MS²» on the chromatogram", peak)
        def other_file():
            pg.locator("#flst .fl", has_text="HR_DDA-Fusion-t30").first.click(); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1.k===E.files.find(f=>f.label==='HR_DDA-Fusion-t30').k&&t.s1._a&&t.s1._a.markN!=null})()", 30000)
            pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);await DDA.selectMs2(t.s2,D.sid[5])})()"); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2._scan&&t.s2._scan.filter})()")
            v = pg.evaluate("(()=>{const t=" + TRIO + ";return {k2:t.s2.k,file:E.files[t.s2.k].file,f1:E.files[t.s1.k].file,filter:t.s2._scan.filter,leg:t.s2.leg.textContent}})()"); print(v)
            assert v["file"].split("#")[0] == v["f1"].split("#")[0], v
            assert "ITMS" in v["filter"] and "cid35" in v["filter"] and "HCD" not in v["leg"], v
        step("second DDA file: its markers appear and the MS2 panel shows ITS scan (Fusion CID), not one of the first file", other_file)
finally:
    r.close()
report = [(n, s) for n, s in steps]
for n, s in report: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -- " + s))
bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
for e in bad: print("ERR", e)
sys.exit(1 if any(s != "ok" for _, s in steps) or bad else 0)
