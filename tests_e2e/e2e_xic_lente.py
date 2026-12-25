"""V-5: lens of the spectrum (low and high resolution): hovering a peak shows the XIC of that ion (one file) with the same numbers as api/xic (E1), one request in
flight and the last peak wins on a fast sweep, Esc closes, click or Enter makes it the XIC panel of the button, keyboard only, data table, axe, preference off;
the lens draws the trace and the scan line only (no tint, no label); XICDRAW.draw keeps the supported-peak tint for other callers, a spike stays a line, pinned evidence (#4766)."""
# covers: mzlab/web/xic-spettro.js, mzlab/web/xic-lente.js, mzlab/web/xic-lente-disegno.js, mzlab/web/qualita.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
AXE = axe_path()
RUN = "axe.run(%s, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.nodes.length]))"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_xic_lente.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
SPEC = "E.panels.find(p=>p.type==='spec'&&p.tab==='full')"
XP = "E.panels.find(p=>p.type==='xic')"
PEAKS = "(()=>{const p=%s,q=p.cv.getBoundingClientRect(),a=p._a,d=a.data[0].d,out=[];(a.lbls||[]).forEach(l=>{if(l.m==null)return;let b=0;d.mz.forEach((v,i)=>{if(Math.abs(v-l.m)<Math.abs(d.mz[b]-l.m))b=i});if(!out.some(o=>o.mz==l.m))out.push({mz:l.m,x:q.left+a.X(d.mz[b]),y:q.top+a.Y(d.y[b])+8})});return out.sort((u,v)=>u.x-v.x)})()"
LENS = ".pnl .xl:not([hidden])"
TRACK = "(()=>{if(window.__xl)return;const o=window.fetch;window.__xl={n:0,cur:0,max:0};window.fetch=function(u){const k=String(u&&u.url||u);if(k.includes('xicbin')){__xl.n++;__xl.cur++;__xl.max=Math.max(__xl.max,__xl.cur);return o.apply(this,arguments).finally(()=>{__xl.cur--})}return o.apply(this,arguments)}})()"
def lens_trace(pg, S):
    return pg.evaluate(f"(()=>{{const p={S},t=XICLENS.trace(p);return t&&{{rt:t.rt,y:t.y,m:XICLENS.shown(p)}}}})()")
def api_trace(pg, S, m, K):
    return pg.evaluate(f"(()=>{{const p={S},r=XICBTN.lensArgs(p,{m});return J('api/xic?k='+r.f.k+'&mz='+r.args[0]+'&tol='+r.args[1]+'&level='+r.f.lv).then(j=>j.traces[0])}})()")
def same(a, b): return a["y"] == b["y"] and a["rt"] == (b.get("rt") or b.get("x"))
def bar_of(page, expr, id):
    """The #pbar button `id` of the panel given by the JS expression `expr` on `page` (selects the panel first)."""
    page.evaluate(f"(() => {{ document.querySelectorAll('[data-e2e-pick]').forEach(x => x.removeAttribute('data-e2e-pick')); ({expr}).el.setAttribute('data-e2e-pick', '1'); }})()")
    return bar_loc(page, ".pnl[data-e2e-pick]", id)


def head_of(page, expr, id):
    """The header button `id` of the panel given by the JS expression `expr` (the lens switch lives in the spectrum header)."""
    page.evaluate(f"(() => {{ document.querySelectorAll('[data-e2e-pick]').forEach(x => x.removeAttribute('data-e2e-pick')); ({expr}).el.setAttribute('data-e2e-pick', '1'); }})()")
    return page.locator(f'.pnl[data-e2e-pick] .hd [data-a="{id}"]')
r = Run(port=8879, wd="/tmp/wd79")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg)
        K = pg.evaluate("E.files[0].k")
        pg.evaluate(TRACK)
        def pk(): return pg.evaluate(PEAKS % SPEC)
        def hover_lr():
            ps = pk(); assert len(ps) >= 4, len(ps)
            t = ps[2]; pg.mouse.move(t["x"] - 40, t["y"]); pg.mouse.move(t["x"], t["y"], steps=3)
            pg.wait_for_selector(LENS, timeout=10000); frames(pg, 3)
            got = lens_trace(pg, SPEC); assert got and got["m"] == t["mz"], (got and got["m"], t["mz"])
            assert same(got, api_trace(pg, SPEC, t["mz"], K)), "the lens differs from api/xic"
            box = pg.evaluate("(()=>{const b=document.querySelector('.pnl .xl:not([hidden])').getBoundingClientRect();return [b.width,b.height]})()")
            assert box[0] >= 160 and box[1] >= 90, box
            cvb = pg.evaluate("(()=>{const l=document.querySelector('.pnl .xl:not([hidden])'),c=l.querySelector('canvas'),d=window.devicePixelRatio||1;return [c.width/d,c.height/d,l.getBoundingClientRect().width,l.getBoundingClientRect().height]})()")
            assert abs(cvb[0] - cvb[2]) <= 2 and cvb[1] <= cvb[3], ("the canvas is not drawn at the size of the lens", cvb)     # a canvas left at its default 300 px was scaled and clipped: no axis, a hairline peak
            assert pg.query_selector(".pnl .xl:not([hidden]) .xl-z"), "no button for the whole run"
            assert pg.evaluate(f"(()=>{{const l=document.querySelector('.pnl .xl').getBoundingClientRect();return l.left>{t['x']}+2||l.right<{t['x']}-2||l.bottom<{t['y']}-8}})()"), "the lens covers the peak under the pointer"
        step("LR: hovering a peak shows the lens, same traces as api/xic (Object.is), size, not over the peak", hover_lr)
        def fixed_place():
            ps = pk(); rects = []
            for t in (ps[1], ps[len(ps) - 2], ps[2]):
                pg.keyboard.press("Escape"); pg.mouse.move(2, 2); frames(pg, 2)
                pg.mouse.move(t["x"] - 30, t["y"]); pg.mouse.move(t["x"], t["y"], steps=3); pg.wait_for_selector(LENS, timeout=10000); frames(pg, 3)
                r = pg.evaluate("(()=>{const l=document.querySelector('.pnl .xl:not([hidden])').getBoundingClientRect(),c=XICLENS&&E.panels.find(p=>p.type==='spec'&&p.tab==='full').cv.getBoundingClientRect();return {l:l.left,r:l.right,t:l.top,b:l.bottom,ct:c.top,cl:c.left,cr:c.right}})()")
                assert abs(r["t"] - r["ct"]) < 6, ("the lens is not at the top edge of the plot", r)
                assert not (r["l"] - 1 <= t["x"] <= r["r"] + 1 and r["t"] - 1 <= t["y"] <= r["b"] + 1), ("the lens is over the pointer", r, t)
                assert not (r["l"] - 1 <= t["x"] <= r["r"] + 1 and t["y"] - 8 <= r["b"]), ("the lens is over the peak", r, t)
                rects.append(round(r["l"] - r["cl"]))
            lab = pg.evaluate("(()=>{const e=document.querySelector('.pnl .xl');return [e.title,e.getAttribute('aria-label'),!!e.querySelector('.xl-t,.xl-x')]})()")
            assert lab[0] and "\u00b7" in lab[0] and lab[0] in lab[1] and not lab[2], lab    # ion and file are the tooltip: no title row, no DOM axis
        step("the lens is in a fixed corner of the plot (the other one when the peak or the pointer is in it), with the file name as tooltip", fixed_place)
        def right_click():
            t = pk()[2]; pg.keyboard.press("Escape"); pg.mouse.move(2, 2); frames(pg, 2)
            pg.mouse.move(t["x"] - 30, t["y"]); pg.mouse.move(t["x"], t["y"], steps=3); pg.wait_for_selector(LENS, timeout=10000)
            pg.mouse.click(t["x"], t["y"], button="right"); pg.wait_for_selector("#ctx div", timeout=5000); frames(pg, 2)
            assert pg.evaluate("document.querySelectorAll('.pnl .xl:not([hidden])').length") == 0, "the lens stays under the context menu"
            pg.keyboard.press("Escape"); pg.mouse.move(2, 2); frames(pg, 2)
        step("a right click closes the lens: it never overlaps the context menu", right_click)
        def sweep():
            ps = pk(); pg.keyboard.press("Escape"); pg.mouse.move(2, 2); frames(pg, 3)
            pg.evaluate("window.__xl.max=0;window.__xl.n=0")
            order = (ps * 3)[:20]
            for t in order: pg.mouse.move(t["x"], t["y"])
            last = order[-1]
            pg.wait_for_function(f"XICLENS.shown({SPEC})==={last['mz']}&&XICLENS.trace({SPEC})", timeout=10000)
            st = pg.evaluate("window.__xl"); print(st)
            assert st["max"] <= 1, st
            assert same(lens_trace(pg, SPEC), api_trace(pg, SPEC, last["mz"], K))
        step("LR: a fast sweep over 20 peaks: one request in flight, the last peak wins", sweep)
        last_m = [None]
        def esc():
            last_m[0] = pg.evaluate(f"XICLENS.shown({SPEC})"); assert last_m[0] is not None
            pg.keyboard.press("Escape"); frames(pg, 2); assert not pg.query_selector(LENS)
            ps = pk(); t = next(o for o in ps if o["mz"] == last_m[0]); pg.mouse.move(t["x"] + 1, t["y"]); frames(pg, 4); assert not pg.query_selector(LENS), "Esc: the same peak does not reopen it"
            pg.mouse.move(2, 2); frames(pg, 2); pg.mouse.move(t["x"], t["y"], steps=2); pg.wait_for_selector(LENS, timeout=10000)
        step("Esc closes the lens; it comes back on leaving and entering the peak", esc)
        def wheel_closes():
            pg.mouse.wheel(0, 120); frames(pg, 3); assert not pg.query_selector(LENS), "the wheel closes it"
        step("scroll closes the lens", wheel_closes)
        def grace():
            ps = pk(); t = ps[3]; pg.mouse.move(t["x"] - 30, t["y"]); pg.mouse.move(t["x"], t["y"], steps=3); pg.wait_for_function(f"XICLENS.shown({SPEC})==={t['mz']}", timeout=10000)
            pg.mouse.move(t["x"], pg.evaluate(f"{SPEC}.cv.getBoundingClientRect().top") - 20, steps=2)      # off the spectrum: the lens waits for the pointer to reach it
            assert pg.query_selector(LENS), "the lens went at once when the pointer left the peak"
            pg.wait_for_function("!document.querySelector('.pnl .xl:not([hidden])')", timeout=5000)
        step("the lens waits a moment after the pointer left its peak, then goes", grace)
        def same_ion():
            # the lens shows the ion the hover box names (specPick): on a label exactly that label's peak, elsewhere the highlighted peak, labelled or not (owner, 11 Dec)
            g = pg.evaluate(f"""(()=>{{const p={SPEC},a=p._a,q=p.cv.getBoundingClientRect(),d=a.data[0].d,ls=(a.lbls||[]).filter(l=>l.m!=null),on=m=>ls.some(l=>Math.abs(l.m-m)<1e-6);
              let u=null;for(let i=0;i<d.mz.length;i++){{const x=a.X(d.mz[i]);if(x<M.l+40||x>a.W-M.r-40||!(d.y[i]>0))continue;const s=a.snap(x);if(s&&s.m!=null&&!on(s.m)&&ls.every(l=>Math.abs(l.x+l.w/2-x)>12)){{u={{x:q.left+x,y:q.top+a.H-M.b-4,m:s.m}};break}}}}
              const l=ls[1];return {{u,l:l&&{{x:q.left+l.x+l.w/2,y:q.top+l.y+l.h/2,m:l.m}}}}}})()""")
            assert g["u"] and g["l"], g
            pg.mouse.move(2, 2); pg.mouse.move(g["u"]["x"], g["u"]["y"], steps=3); pg.wait_for_function(f"XICLENS.shown({SPEC})==={g['u']['m']}", timeout=10000)
            pg.mouse.move(g["l"]["x"], g["l"]["y"], steps=3); pg.wait_for_function(f"XICLENS.shown({SPEC})==={g['l']['m']}", timeout=10000)
            pg.mouse.move(2, 2); pg.keyboard.press("Escape")
        step("the lens shows the ion under the pointer: an unlabelled peak by its own m/z, a label by its peak", same_ion)
        def commit():
            ps = pk(); t = ps[3]; pg.mouse.move(t["x"] - 30, t["y"]); pg.mouse.move(t["x"], t["y"], steps=3); pg.wait_for_function(f"XICLENS.shown({SPEC})==={t['mz']}&&XICLENS.trace({SPEC})", timeout=10000); frames(pg, 2)
            b = pg.evaluate("(()=>{const b=document.querySelector('.pnl .xl:not([hidden])').getBoundingClientRect();return [b.left+b.width/2,b.top+b.height/2]})()")
            for _ in range(4):      # the way to the lens may cross other peaks and the lens may move to the other corner: follow it until the pointer is on it
                pg.mouse.move(b[0], b[1], steps=4); frames(pg, 2)
                b2 = pg.evaluate("(()=>{const b=document.querySelector('.pnl .xl:not([hidden])').getBoundingClientRect();return [b.left+b.width/2,b.top+b.height/2,b.left,b.right,b.top,b.bottom]})()")
                if b2[2] <= b[0] <= b2[3] and b2[4] <= b[1] <= b2[5]: break
                b = b2[:2]
            assert pg.query_selector(LENS), "the lens stays while the pointer is on it"
            # the lens is in a corner: the way to it may cross other peaks, the click opens what the lens shows
            pg.wait_for_function(f"XICLENS.trace({SPEC})", timeout=10000)
            t = {"mz": pg.evaluate(f"XICLENS.shown({SPEC})")}
            want = api_trace(pg, SPEC, t["mz"], K)
            pg.mouse.click(b[0], b[1]); ready(pg)
            pg.wait_for_function(f"(()=>{{const p={XP};return p&&p._a&&p._a.sr&&p._a.sr.length}})()", timeout=20000)
            assert not pg.query_selector(LENS)
            s = pg.evaluate(f"{XP}._a.sr.find(q=>q.k=={K})"); print(pg.evaluate(f"[{XP}.traces, XICBTN.lensArgs({SPEC},{t['mz']}).args]"), len(s["y"]), len(want["y"]), max(s["y"]), max(want["y"]))
            assert s["y"] == want["y"], ("the panel differs from the lens", t["mz"], pg.evaluate(f"{XP}.traces"))
            assert pg.evaluate(f"XICBTN.chosen({SPEC})") == t["mz"]
        step("a click on the lens makes the XIC panel of the button (same trace)", commit)
        def key_only():
            pg.evaluate(f"{SPEC}.cv.focus()"); pg.keyboard.press("."); frames(pg, 4)
            pg.wait_for_selector(LENS, timeout=10000)
            m = pg.evaluate(f"XICBTN.chosen({SPEC})"); assert pg.evaluate(f"XICLENS.shown({SPEC})") == m
            live = pg.evaluate("[...document.querySelectorAll('[role=status]')].map(e=>e.textContent).join('|')"); assert "XIC" in live, live
            pg.keyboard.press("Tab"); assert pg.evaluate("document.activeElement.classList.contains('xl')"), pg.evaluate("document.activeElement.outerHTML.slice(0,80)")
            assert pg.get_attribute(".pnl .xl", "aria-label")
            pg.keyboard.press("t"); pg.wait_for_selector("dialog#tdati", timeout=5000)
            # the table writes 1000 rows at a time and the rest on scroll: scroll to the end, then count the data rows
            for _ in range(20):
                if not pg.query_selector("#tdati tr.td-more"): break
                pg.evaluate("(()=>{const s=document.querySelector('#tdati .td-sc'); s.scrollTop=s.scrollHeight})()"); frames(pg, 3)
            rows = pg.evaluate("document.querySelectorAll('#tdati tbody tr:not(.td-more)').length"); t = lens_trace(pg, SPEC)
            assert rows == len(t["rt"]), (rows, len(t["rt"]))
            first = pg.evaluate("[...document.querySelectorAll('#tdati tbody tr')[0].children].map(c=>c.textContent)"); assert first[1] == str(float(t["y"][0])).rstrip("0").rstrip(".") or float(first[1]) == t["y"][0], first
            pg.keyboard.press("Escape"); frames(pg, 3)
            pg.wait_for_selector(LENS, timeout=3000); pg.focus(".pnl .xl")
            if AXE:
                pg.add_script_tag(path=AXE); v = pg.evaluate(RUN % "'#dpanels'"); assert not v, v
            n0 = pg.evaluate("E.panels.filter(p=>p.type==='xic').length")
            pg.keyboard.press("Enter"); ready(pg); frames(pg, 4)
            assert not pg.query_selector(LENS) and pg.evaluate("E.panels.filter(p=>p.type==='xic').length") == n0
            assert pg.evaluate(f"{XP}.traces.length") == 1
        step("keyboard only: the key chooses, the lens is reached with Tab, T gives the data table, Enter opens the panel; axe", key_only)
        def pref():
            pg.evaluate("XICBTN.setLens(false)"); ps = pk(); t = ps[1]
            pg.mouse.move(2, 2); pg.mouse.move(t["x"], t["y"], steps=3); frames(pg, 5); assert not pg.query_selector(LENS)
            pg.evaluate("XICBTN.setLens(true)")
        step("the preference switches the lens off", pref)
        def gate():
            # the lens and its switch exist on every MS1 spectrum, low resolution included (the XIC button's unit window); none on MS2
            S = "E.panels.find(p=>p.type==='spec'&&p.level===1&&p.tab==='full')"
            assert pg.evaluate(f"XICBTN.lens.ok({S})") is True and head_of(pg, S, "xicp").is_visible(), "a low-resolution MS1 spectrum has no lens switch"
            assert pg.evaluate(f"XICBTN.lens.ok({{...{S},level:2}})") is False, "an MS2 spectrum has a lens"
            lab = pg.evaluate(f"XICBTN.lensArgs({S}, 289.2).text"); assert "\u2013" in lab and "ppm" not in lab, lab
        step("LR: MS1 spectrum has the lens and its switch (unit window), MS2 none", gate)
        def toggle():
            B = lambda: head_of(pg, SPEC, "xicp"); v = [B().get_attribute("aria-pressed"), B().get_attribute("title")]; assert v == ["true", pg.evaluate("I18N.t('xiclens.toggle')")], v
            B().click(); frames(pg, 2); assert B().get_attribute("aria-pressed") == "false" and not pg.evaluate("UIP.xicLens")
            ps = pk(); t = ps[1]; pg.mouse.move(2, 2); pg.mouse.move(t["x"], t["y"], steps=3); frames(pg, 5); assert not pg.query_selector(LENS)
            B().click(); frames(pg, 2); assert B().get_attribute("aria-pressed") == "true" and pg.evaluate("UIP.xicLens")
            pg.keyboard.press("Escape")
        step("the button in the spectrum header switches the lens on and off (aria-pressed), on by default", toggle)
        def scope():
            B = lambda: head_of(pg, SPEC, "xicf"); assert B().get_attribute("aria-pressed") == "false" and not pg.evaluate("UIP.xicFull")
            assert B().get_attribute("title") == pg.evaluate("I18N.t('xiclens.fullrun')")
            pg.evaluate("UIP.xicLens = false"); B().click(); frames(pg, 2)           # reachable while the lens itself is off
            assert B().get_attribute("aria-pressed") == "true" and pg.evaluate("UIP.xicFull"), "whole run"
            B().click(); frames(pg, 2); assert B().get_attribute("aria-pressed") == "false" and not pg.evaluate("UIP.xicFull"), "peak window"
            pg.evaluate("UIP.xicLens = true")
        step("the scope button (peak window / whole run) works while the lens is off", scope)
        def touch():
            ps = pk(); t = ps[0]; pg.mouse.move(2, 2); frames(pg, 2)
            pg.mouse.click(t["x"], t["y"]); pg.wait_for_selector(LENS, timeout=10000)
            h = pg.evaluate("(()=>{const b=document.querySelector('.pnl .xl:not([hidden])').getBoundingClientRect();return [b.width,b.height]})()"); assert h[0] >= 40 and h[1] >= 40, h
            pg.keyboard.press("Escape")
        step("a tap (mouse events of a tap) shows the lens; target >= 40 px", touch)
        def mem():
            n = pg.evaluate("XICLENS.cacheSize()"); assert n <= 64, n
        step("the cache keeps at most 64 traces", mem)
        assert not pg.evaluate("window.MZLAB_LR_MISS&&window.MZLAB_LR_MISS.length"), pg.evaluate("window.MZLAB_LR_MISS")

        def narrow_peak():
            # a 0.05 min peak on a 20 min axis at 160 px: a visible peak (tall, filled as a candidate of the engine), round equidistant ticks, no "min" on them
            r = pg.evaluate("""(async()=>{const n=4000,rt=[],y=[];for(let i=0;i<n;i++){const t=20*i/(n-1);rt.push(t);const q=Math.sin(i*12.9898)*43758.5453;y.push(Math.exp(-(((t-14.3)/0.015)**2)/2)*1000+1+(q-Math.floor(q))*2)}
              const cs=(await QUALITA.candidates(rt,y,3,5)).candidates;
              const c=document.createElement('canvas');c.width=160;c.height=96;const g=c.getContext('2d');
              const d=XICDRAW.draw(g,160,96,{rt,y},{line:'#888',ink:'#000',muted:'#444',accent:'#d00',scanRt:null,label:true,cands:cs});
              const im=g.getImageData(0,0,160,96).data;let top=96,fill=0;
              for(let yy=0;yy<96;yy++)for(let xx=0;xx<160;xx++){const i=(yy*160+xx)*4;if(im[i]>150&&im[i+1]<150&&im[i+2]<150&&im[i+3]>30){if(yy<top)top=yy;fill++}}
              let run=0;for(let xx=Math.round(d.ax)-1;xx<=Math.round(d.ax)+1;xx++){let k=0;for(let yy=Math.round(d.y1)-1;yy>=0&&im[(yy*160+xx)*4+3]>40;yy--)k++;run=Math.max(run,k)}
              return {d:{y0:d.y0,y1:d.y1,ay:d.ay,pick:d.pick&&d.pick.apex},n:cs.length,top,fill,run,ticks:XICDRAW.ticks(rt[0],rt[n-1])}})()""")
            assert r["n"] == 1, r
            # the peak is under 1 px wide: its tint is a sliver and the black trace line carries it, so the test reads the apex (tall, labelled) and that a candidate is drawn
            h = r["run"] / (r["d"]["y1"] - r["d"]["y0"]); assert h >= .85, ("the narrow peak is not drawn up to its apex", h, r)    # rendered pixels of the trace in the apex column
            assert abs(r["d"]["pick"] - 14.3) < .1 and r["fill"] >= 1, ("the narrow peak is not the picked candidate", r); assert r["ticks"]["vals"] == [0, 5, 10, 15, 20], r["ticks"]
        step("a 0.05 min peak on 20 min at 160 px is a tall labelled candidate; the axis has round equidistant ticks", narrow_peak)
        def spike():
            # #4766: a tiny autoscaled XIC whose top is one electronic spike: a plain line (no accent pixel, no apex label); the real small peak is the only fill
            r = pg.evaluate("""(async()=>{const n=600,rt=[],y=[];for(let i=0;i<n;i++){const t=6*i/(n-1);rt.push(t);const q=Math.sin(i*12.9898)*43758.5453;y.push(20+(q-Math.floor(q))*6+Math.exp(-(((t-4)/0.03)**2)/2)*60)}
              y[150]=900;const j=await QUALITA.candidates(rt,y,3,5),c=document.createElement('canvas');c.width=232;c.height=130;const g=c.getContext('2d'),txt=[],ft=g.fillText.bind(g);
              g.fillText=(s,x,yy,m)=>{txt.push(s);ft(s,x,yy,m)};
              const d=XICDRAW.draw(g,232,130,{rt,y},{line:'#888',ink:'#000',muted:'#444',accent:'#d00',scanRt:rt[150],label:true,cands:j.candidates,title:'m/z 1',max:'Max'});
              const im=g.getImageData(0,0,232,130).data,red=[];for(let yy=0;yy<130;yy++)for(let xx=0;xx<232;xx++){const i=(yy*232+xx)*4;if(im[i]>150&&im[i+1]<150&&im[i+2]<150&&im[i+3]>30)red.push(xx)}
              const X=v=>d.x0+v/6*(d.x1-d.x0);return {j,red:[Math.min(...red),Math.max(...red)],spx:X(rt[150]),pkx:X(4),txt,pick:d.pick&&d.pick.apex}})()""")
            j = r["j"]; assert len(j["candidates"]) == 1 and abs(j["candidates"][0]["apex"] - 4) < 0.05, j
            assert any(x["reason"] == "spike" for x in j["refused"]), j["refused"]
            assert r["red"][0] > r["spx"] + 20 and abs(r["red"][1] - r["pkx"]) < 15, r
            assert "1.5" not in r["txt"] and "4.0" in r["txt"], r["txt"]           # the scan sits on the spike: the label goes to the real peak, never to the spike
            assert any(t.startswith(" \u00b7 Max") for t in r["txt"]) and not any("NL" in t for t in r["txt"]), r["txt"]
        step("a lone spike stays a line: no fill, no label; the real small peak is filled and labelled; Max replaces NL", spike)
        def quiet():
            # owner, 15 Dec: single-ion noise (bumps of one or two scans on a zero line) marks nothing; a speck under 4 px next to a big peak gets no tint; a real peak is a faint
            # tint with its baseline, never a thick stroke over the trace (no accent pixel above the trace line)
            r = pg.evaluate("""(async()=>{const n=600,rt=[],a=[],b=[];for(let i=0;i<n;i++){rt.push(6*i/(n-1));a.push(0);const t=rt[i];b.push(Math.exp(-(((t-4)/0.12)**2)/2)*1000+30*Math.exp(-(((t-1)/0.05)**2)/2)+1)}
              for(const k of [60,150,260,400,520]){a[k-1]=30;a[k]=100;a[k+1]=k%2?100:20}
              const draw=async y=>{const j=await QUALITA.candidates(rt,y,3,5),c=document.createElement('canvas');c.width=232;c.height=130;const g=c.getContext('2d'),txt=[],ft=g.fillText.bind(g);
                g.fillText=(s,x,yy,m)=>{txt.push(s);ft(s,x,yy,m)};
                const cs=XICCANDS.list(j,{y}),d=XICDRAW.draw(g,232,130,{rt,y},{line:'#888',ink:'#000',muted:'#444',accent:'#d00',scanRt:null,label:true,cands:cs,title:'m/z 1',max:'Max'});
                const im=g.getImageData(0,0,232,130).data;let red=0,top=130;for(let yy=0;yy<130;yy++)for(let xx=0;xx<232;xx++){const i=(yy*232+xx)*4;if(im[i]>150&&im[i+1]<150&&im[i+2]<150&&im[i+3]>30){red++;if(yy<top)top=yy}}
                return {n:j.candidates.length,shown:cs?cs.length:0,red,top,txt,y0:d.y0,y1:d.y1,pick:d.pick&&d.pick.apex}};
              return {noise:await draw(a),peak:await draw(b)}})()""")
            assert r["noise"]["n"] == 0 and r["noise"]["red"] == 0 and r["noise"]["pick"] is None, r["noise"]
            assert r["peak"]["n"] == 2 and r["peak"]["shown"] == 1, ("the speck is a candidate of the engine but is not shown", r["peak"])
            assert r["peak"]["red"] > 0 and abs(r["peak"]["pick"] - 4) < .1, r["peak"]
        step("noise of one or two scans marks nothing; a real peak is a faint tint with a baseline", quiet)
        def evidence():
            # pinned (a tap): the lens says the S/N of the peak under the scan line, or that none is there; asked once per trace (cache), never per frame
            pg.evaluate("(()=>{const q=QUALITA,o=q.candidates;window.__xlc=0;q.candidates=function(){__xlc++;return o.apply(this,arguments)}})()")
            ps = pk(); t = ps[1]; pg.mouse.move(2, 2); frames(pg, 2)
            pg.mouse.click(t["x"], t["y"]); pg.wait_for_selector(LENS, timeout=10000)
            pg.wait_for_function("()=>{const p=" + SPEC + ";return !!XICLENS.cands(p)}", timeout=10000)
            c = pg.evaluate(f"XICLENS.cands({SPEC})"); assert c["schema"] == "trace-candidates/1" and c["state"] == "ok", c
            lab = pg.get_attribute(".pnl .xl", "aria-label"); words = [pg.evaluate("I18N.t('xiclens.noPeak')"), "S/N", pg.evaluate("I18N.t('xiclens.snZero',{scans:0})").split(" ")[0]]
            assert any(w in lab for w in words), lab
            # the lens is the trace and the scan line only (owner, 15 Dec): no coloured pixel, so no tint, baseline or apex mark, whatever the peak shape
            chroma = pg.evaluate("(()=>{const c=document.querySelector('.pnl .xl:not([hidden]) canvas'),d=c.getContext('2d').getImageData(0,0,c.width,c.height).data;let n=0;for(let i=0;i<d.length;i+=4)if(d[i+3]>20&&Math.max(d[i],d[i+1],d[i+2])-Math.min(d[i],d[i+1],d[i+2])>60)n++;return n})()")
            assert chroma == 0, ("the lens draws coloured pixels beyond the trace", chroma)
            # the apex label is neutral ink, so pixels cannot tell it apart: the lens must ask the drawing for no label and no candidate marks, with a supported candidate in the trace
            assert c["candidates"], "the test trace has no supported candidate"
            pg.evaluate("(()=>{const d=XICDRAW.draw,r=[];XICDRAW.draw=function(g,w,h,t,o){r.push([o.label,o.cands]);return d.apply(this,arguments)};window.__xld=r;return 1})()")
            n1 = pg.evaluate("__xlc"); pg.keyboard.press("Escape"); frames(pg, 2)
            for _ in range(3):
                pg.mouse.move(2, 2); frames(pg, 2); pg.mouse.move(t["x"], t["y"], steps=4); pg.wait_for_selector(LENS, timeout=10000); frames(pg, 3)
            assert pg.evaluate("__xlc") == n1, ("the same trace was judged again", n1, pg.evaluate("__xlc"))
            calls = pg.evaluate("__xld")
            assert calls and all(l is False and k is None for l, k in calls), ("the lens asked for an apex label or candidate marks", calls)
            pg.keyboard.press("Escape")
        step("pinned: S/N or 'no supported peak' of the scan line; the candidates of a trace are asked once", evidence)

        # ---- high resolution
        D = synth("xicbtn")
        pg2 = r.page(p)
        load(pg2, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2); pg2.evaluate("setTab('full')"); ready(pg2)
        S1 = "E.panels.find(p=>p.type==='spec'&&p.level===1)"
        KH = pg2.evaluate("E.files.find(f=>f.file.endsWith('#MS1')).k")
        def hr_gate():
            assert pg2.evaluate("XICBTN.lens.ok(E.panels.find(p=>p.type==='spec'&&p.level===1))") is True and head_of(pg2, "E.panels.find(p=>p.type==='spec'&&p.level===1)", "xicp").is_visible()
            assert pg2.evaluate("XICBTN.lens.ok({...E.panels.find(p=>p.type==='spec'&&p.level===1),level:2})") is False, "an MS2 spectrum has no lens"
        step("HR MS1 keeps the lens switch; an MS2 spectrum has none", hr_gate)
        def hr_lens():
            ps = pg2.evaluate(PEAKS % S1); assert ps, "no labelled peak"
            t = max(ps, key=lambda o: -o["y"]); pg2.mouse.move(t["x"] - 30, t["y"]); pg2.mouse.move(t["x"], t["y"], steps=3)
            pg2.wait_for_selector(LENS, timeout=15000); frames(pg2, 3)
            got = lens_trace(pg2, S1); assert got and got["m"] == t["mz"]
            assert same(got, api_trace(pg2, S1, t["mz"], KH)), "HR: the lens differs from api/xic"
            lab = pg2.get_attribute(".pnl .xl", "title"); print(lab); assert "ppm" in lab, lab
        step("HR: the lens shows the XIC with the ppm window of the profile, same numbers as api/xic", hr_lens)
        print([e for e in r.errs if e[0] != "console.warning"])
        assert not pg2.evaluate("window.MZLAB_LR_MISS&&window.MZLAB_LR_MISS.length")
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
sys.exit(1 if bad else 0)
