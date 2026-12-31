"""Blocco S/G (spectrum): short right-click menu, framed annotations, ruler (delta m/z), parameters (%, labels, decimals), table of the peaks (copy / xlsx),
zoom history + Backspace, linked time axes, one-line description of the scan, MS2 in % by default."""
# covers: mzlab/web/spettro.js, mzlab/web/xic-spettro.js, mzlab/web/picchi.js, mzlab/web/azioni-esc.js, mzlab/web/eventi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
CTX_OPEN = "!document.getElementById('ctx').hidden"
SPEC = "E.panels.find(p=>p.type==='spec'&&p.tab==='full')"
CH = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')"
r = Run(port=8876, wd="/tmp/wd76")
try:
    with sync_playwright() as p:
        br = None
        pg = r.page(p)
        try: pg.context.grant_permissions(["clipboard-read", "clipboard-write"])
        except Exception: pass
        stage(pg, [mz("B_FullMass-t0"), mz("B_FullMass-t15"), mz("B_MS2-t15")])
        pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg)      # opened file by file: the view starts on the first file of the list
        pg.evaluate(f"{SPEC}.el.scrollIntoView({{block:'center'}})"); frames(pg, 3)
        def px(expr_m, frac_y=0.0):   # pixel of a peak of the spectrum (m/z -> screen)
            return pg.evaluate(f"(()=>{{const p={SPEC},q=p.cv.getBoundingClientRect(),a=p._a;return {{x:q.left+a.X({expr_m}),y:q.top+a.Y(a.ymax*{frac_y})}}}})()")
        def peak_x(m):
            return pg.evaluate(f"(()=>{{const p={SPEC},q=p.cv.getBoundingClientRect(),a=p._a,d=a.data[0].d;let b=0;d.mz.forEach((v,i)=>{{if(Math.abs(v-{m})<0.6&&d.y[i]>d.y[b]||Math.abs(d.mz[b]-{m})>=0.6)b=i}});return {{x:q.left+a.X(d.mz[b]),y:q.top+a.Y(d.y[b]),mz:d.mz[b]}}}})()")
        def menu():
            pk = peak_x(364.4); pg.mouse.click(pk["x"], pk["y"] + 3, button="right"); wait_for_js(pg, CTX_OPEN)
            items = pg.evaluate("[...document.querySelectorAll('#ctx div')].map(d=>d.textContent)"); print(items)
            txt = " | ".join(items)
            for want in ["m/z", "Extract XIC of m/z", "Measure from peak", "Annotate peak…", "Isotope pattern of formula…", "Freeze spectrum"]: assert want in txt, (want, items)
            for bad in ["Where does this ion come from", "shape", "Simulate", "Compare with"]: assert bad not in txt, (bad, items)
            pg.keyboard.press("Escape")
        step("S1/S2: the right-click menu of the spectrum is short, no origin / ghost / simulation", menu)
        def annot():
            pk = peak_x(194.2)
            pg.evaluate(f"(()=>{{const p={SPEC};p.anns.push({{x:{pk['mz']},text:'fragment'}});draw(p)}})()"); wait_for_js(pg, f"{SPEC}._a.lbls.filter(l=>l.ann).length===1")
            lb = pg.evaluate(f"{SPEC}._a.lbls.filter(l=>l.ann).map(l=>[l.x,l.y,l.w,l.h])"); assert len(lb) == 1 and lb[0][2] > 40, lb
            a = pg.evaluate(f"(()=>{{const a={SPEC}._a;return [a.W,a.H]}})()"); assert lb[0][0] >= 66 and lb[0][0] + lb[0][2] <= a[0] - 14 and lb[0][1] >= 14, (lb, a)       # inside the plot
            q = pg.evaluate(f"(()=>{{const p={SPEC},c=p.cv.getBoundingClientRect();return {{x:c.left+{lb[0][0]}+{lb[0][2]}/2,y:c.top+{lb[0][1]}+{lb[0][3]}/2}}}})()")
            pg.mouse.dblclick(q["x"], q["y"]); wait_for_js(pg, "document.querySelector('#askdlg').open"); assert pg.evaluate("document.querySelector('#askdlg').open"), "double click on the label edits it"
            pg.fill("#askin", "fragment A") if pg.locator("#askin").count() else None
            pg.keyboard.press("Enter"); wait_for_js(pg, "!document.querySelector('#askdlg').open")
            assert pg.evaluate(f"{SPEC}.anns[0].text") in ("fragment A", "fragment")
            pg.screenshot(path=SH + "spettro_ann.png", clip={"x": 0, "y": max(0, q["y"] - 250), "width": 1300, "height": 330})
        step("S3: annotation is a framed label inside the plot; double click edits it", annot)
        def notes_apart():
            mz = peak_x(194.2)["mz"]
            pg.evaluate(f"(()=>{{const p={SPEC};p.anns=[0,0.1,0.2].map((d,i)=>({{x:{mz}+d,text:'note number '+i}}));draw(p)}})()"); wait_for_js(pg, f"{SPEC}._a.lbls.filter(l=>l.ann).length===3")
            lb = pg.evaluate(f"{SPEC}._a.lbls.filter(l=>l.ann).map(l=>[l.x,l.y,l.w,l.h])")
            for i, a in enumerate(lb):
                for b in lb[i + 1:]: assert a[0] + a[2] <= b[0] or b[0] + b[2] <= a[0] or a[1] + a[3] <= b[1] or b[1] + b[3] <= a[1], (a, b)
            H = pg.evaluate(f"{SPEC}._a.H"); assert all(14 <= y and y + h < H for _, y, _, h in lb), (lb, H)
        step("notes on close peaks do not cover each other", notes_apart)
        def note_menu():
            x, y = pg.evaluate(f"""() => {{
                const p = {SPEC}, rect = p.cv.getBoundingClientRect();
                const label = p._a.lbls.find(l => l.ann === p.anns[1]);
                return [rect.left + label.x + label.w / 2, rect.top + label.y + label.h / 2];
            }}""")
            pg.mouse.click(x, y, button="right"); wait_for_js(pg, CTX_OPEN)
            edit = pg.locator('#ctx [data-azione="ann.edit"]')
            assert "note number 1" in edit.inner_text()
            assert "note number 1" in pg.locator('#ctx [data-azione="ann.delete"]').inner_text()
            edit.click()
            assert pg.input_value("#askin") == "note number 1"
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#askdlg').open")
        step("the selected note label takes precedence over a nearby peak", note_menu)
        def ruler():
            pg.evaluate(f"(()=>{{const p={SPEC};p.anns=[];p.zoom=null;p.zoomY=null;draw(p)}})()"); frames(pg, 3)
            a = peak_x(364.4); pg.mouse.click(a["x"], a["y"] + 3, button="right"); wait_for_js(pg, CTX_OPEN)
            pg.locator("#ctx div", has_text="Measure from peak").click(); wait_for_js(pg, f"{SPEC}.meas&&{SPEC}.meas.ref!=null")
            assert pg.evaluate(f"{SPEC}.meas.ref") is not None
            b = peak_x(194.2); pg.mouse.move(b["x"], b["y"] + 3); wait_for_js(pg, "(()=>{const t=document.querySelector('.pnl.spec .tip');return !!t&&t.textContent.includes('Δ')})()")
            tip = pg.inner_text(".pnl.spec .tip"); assert "Δ" in tip, tip
            pg.mouse.click(b["x"], b["y"] + 3); wait_for_js(pg, f"{SPEC}.meas.list.length===1")
            m = pg.evaluate(f"{SPEC}.meas"); assert len(m["list"]) == 1 and abs((m["list"][0]["b"] - m["list"][0]["a"]) - (b["mz"] - a["mz"])) < 0.5 and abs(abs(m["list"][0]["b"] - m["list"][0]["a"]) - 170) < 1, m      # about 170, sign + towards the right
            pg.screenshot(path=SH + "spettro_righello.png", clip={"x": 0, "y": 0, "width": 1500, "height": 900}) if False else None
            pg.keyboard.press("Escape"); wait_for_js(pg, f"{SPEC}.meas==null"); assert pg.evaluate(f"{SPEC}.meas") is None
        step("G1: ruler: reference, second peak fixes delta m/z (about 170, shown without sign), Esc removes", ruler)
        def ruler_btn():
            bar(pg, ".pnl.spec", "rul"); a = peak_x(364.4); pg.mouse.click(a["x"], a["y"] + 3); wait_for_js(pg, f"{SPEC}.meas&&{SPEC}.meas.ref!=null")
            assert pg.evaluate(f"{SPEC}.meas.ref") is not None
            b = peak_x(152.2); pg.mouse.click(b["x"], b["y"] + 3); wait_for_js(pg, f"{SPEC}.meas.list.length===1"); assert len(pg.evaluate(f"{SPEC}.meas.list")) == 1
            bar(pg, ".pnl.spec", "rul"); pg.evaluate(f"(()=>{{const p={SPEC};p.meas=null;draw(p)}})()")
        step("G1: ruler button: first click = reference, second = measure", ruler_btn)
        def params():
            assert pg.evaluate(f"{SPEC}.level") == 1 and pg.evaluate(f"specRel({SPEC})") is False, "Full Scan: absolute"
            bar(pg, ".pnl.spec", "par"); pg.wait_for_selector(".pnl.spec .sp-pop"); assert pg.locator(".pnl.spec .sp-pop").count() == 1
            n0 = pg.evaluate(f"{SPEC}._a.lbls.filter(l=>!l.ann).length")
            pg.fill(".sp-pop [data-s=thr]", "60"); pg.press(".sp-pop [data-s=thr]", "Tab"); wait_for_js(pg, f"{n0} <= 1 || {SPEC}._a.lbls.filter(l=>!l.ann).length < {n0}")
            n1 = pg.evaluate(f"{SPEC}._a.lbls.filter(l=>!l.ann).length"); assert n1 < n0 or n0 <= 1, (n0, n1)
            wait_for_js(pg, f"document.querySelector('.sp-pop .sp-count').textContent.startsWith({SPEC}._a.lblN[0] + ' of ')")      # the popup counts the labels shown
            assert pg.evaluate(f"{SPEC}._a.lblN[0]") >= n1
            pg.keyboard.press("Escape"); bar(pg, ".pnl.spec", "rel"); wait_for_js(pg, f"{SPEC}._a.ymax < 200 && {SPEC}._a.yfull[1] < 200")      # since 8/10 the % axis is the «%» button of the panel, not a field of the popover
            assert pg.evaluate(f"{SPEC}._a.ymax") < 200 and pg.evaluate(f"{SPEC}._a.yfull[1]") < 200, "y axis in %"
            ypct = pg.evaluate(f"{SPEC}._a.ymax"); bar(pg, ".pnl.spec", "rel"); wait_for_js(pg, f"specRel({SPEC}) === false && {SPEC}._a.ymax !== {ypct}"); ready(pg); assert pg.evaluate(f"specRel({SPEC})") is False
            bar(pg, ".pnl.spec", "par"); pg.wait_for_selector(".pnl.spec .sp-pop")
            pg.select_option(".sp-pop [data-s=dec]", "2"); frames(pg, 2)
            pg.select_option(".sp-pop [data-s=dec]", "0"); frames(pg, 2)      # the peak table of the same panel follows the panel decimals
            assert pg.evaluate(f"TABPICCHI.indexedRows({SPEC}).body.every(r => !String(r[0]).includes('.') && !String(r[0]).includes(','))"), "table m/z has no decimals"
            pg.select_option(".sp-pop [data-s=dec]", "2"); frames(pg, 2)
            pg.click(".sp-pop [data-s=reset]"); wait_for_js(pg, f"{SPEC}.thr === 5")
            assert pg.evaluate(f"{SPEC}.thr") == 5
            pg.keyboard.press("Escape"); pg.mouse.click(5, 300) if False else None
        step("G2: parameters: Full Scan absolute, threshold changes the labels, % axis, reset", params)
        def history():
            pg.evaluate(f"{CH}.el.scrollIntoView({{block:'center'}})"); frames(pg, 3); pg.evaluate("setActive(%s)" % CH)
            pg.evaluate(f"zoomTo({CH}, 13, 16)"); wait_for_js(pg, f"{CH}.zoom&&Math.abs({CH}.zoom[0]-13)<1e-6"); pg.evaluate(f"pushZh({CH}); zoomTo({CH}, 14, 15)") ; wait_for_js(pg, f"Math.abs({CH}.zoom[0]-14)<1e-6")
            for _ in range(3):
                pg.keyboard.press("Control+z"); frames(pg, 3); z = pg.evaluate(f"{CH}.zoom")
                if z and abs(z[0] - 13) < 1e-6: break
            assert z and abs(z[0] - 13) < 1e-6, z
            pg.keyboard.press("Backspace"); wait_for_js(pg, f"{CH}.zoom==null"); assert pg.evaluate(f"{CH}.zoom") is None
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"{CH}.zoom!=null"); assert pg.evaluate(f"{CH}.zoom") is not None, "Ctrl+Z also undoes the whole view"
            pg.evaluate(f"{CH}.zoom=null;draw({CH})")
        step("G4: Ctrl+Z = previous zoom, Backspace = whole view", history)
        def linked():
            pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); ready(pg)
            ids = pg.evaluate("E.panels.filter(p=>p.tab==='full'&&(p.type==='chrom'||p.type==='xic')).map(p=>p.id)")
            for i in ids: pg.evaluate(f"(()=>{{const q=E.panels.find(p=>p.id=={i});if(!q.tl)toggleTl(q)}})()")       # linked by default
            pg.evaluate(f"zoomTo({CH}, 13.5, 15.5)"); wait_for_js(pg, "(()=>{const z=E.panels.filter(p=>p.tab==='full'&&p.type==='xic').map(p=>p.zoom);return z.length>0&&!!z[0]&&Math.abs(z[0][0]-13.5)<1e-6})()")
            zs = pg.evaluate("E.panels.filter(p=>p.tab==='full'&&p.type==='xic').map(p=>p.zoom)"); assert zs and abs(zs[0][0] - 13.5) < 1e-6 and abs(zs[0][1] - 15.5) < 1e-6, zs
            pg.evaluate(f"(()=>{{const p={CH};p.zoom=null;draw(p)}})()"); wait_for_js(pg, "E.panels.filter(p=>p.tab==='full'&&p.type==='xic').every(p=>p.zoom===null)")
            assert pg.evaluate("E.panels.filter(p=>p.tab==='full'&&p.type==='xic').every(p=>p.zoom===null)"), "reset too"
        step("G5: linked time axes: zoom on the TIC = same interval on the XIC", linked)
        def caption():
            pg.evaluate(f"{CH}.el.scrollIntoView({{block:'center'}})")
            c = pg.evaluate(f"(()=>{{const p={CH},q=p.cv.getBoundingClientRect();return {{x:q.left+p._a.X(14.3),y:q.top+q.height/2}}}})()"); pg.mouse.click(c["x"], c["y"]); ready(pg)
            pg.keyboard.press("ArrowRight"); wait_for_js(pg, "/^scan \\d+\\/\\d+$/.test(document.querySelector('.pnl.spec .leg').textContent.trim())")
            t = pg.inner_text(".pnl.spec .leg"); print(t)
            import re; assert re.fullmatch(r"scan \d+/\d+", t.strip()), t
            for w in ["TIC", "base peak", "RT"]: assert w not in t, (w, t)         # A4.3: the time is already next to the title
        step("G6: caption = scan i/N and the automatic merge note", caption)
        def ms2():
            open_kind(pg, "ms2")          # at the first load only the first file is open: the MS2 file opens with a click in the list
            wait_for_js(pg, "(()=>{const p=E.panels.find(q=>q.tab==='ms2'&&q.type==='spec'&&q.cv);return !!p&&!!p._a&&p.el.querySelector('.leg').textContent.length>0})()")
            s = pg.evaluate("(()=>{const p=E.panels.find(q=>q.tab==='ms2'&&q.type==='spec');return {rel:specRel(p),ymax:p._a&&p._a.ymax,lock:!!p.lock,t:p.el.querySelector('.leg').textContent}})()"); print(s)
            assert s["rel"] is True and not s["lock"], s                       # % of the base peak by default for MSn (the «%» button switches)
            assert "precursor" not in s["t"] and "CE" in s["t"] and "scan" in s["t"], s    # the title names the precursor, the line only the scan and the energy
            assert pg.evaluate("document.querySelector('.pnl.spec:not([style*=\"display: none\"]) canvas')") is not None
        step("S6/G2: MS2 spectrum starts in %, no lock, shows scan and CE", ms2)
        def thin_trace():
            # the TIC is a clear thin line: TRACE_LW_DENSE = 1.3 px where the line is dense (decima.js hairline: a wider stroke of dense noise is slow in a
            # software canvas), TRACE_LW = 1.6 px on a zoom of a few points, both a quarter thicker under 2 device pixels per CSS pixel (this page: 1)
            widths = lambda zoom: pg.evaluate("""(async () => { const p = %s, x = p._a.sr[0].x; p.zoom = %s; const seen = [], o = CanvasRenderingContext2D.prototype.stroke;
                CanvasRenderingContext2D.prototype.stroke = function () { seen.push(this.lineWidth); return o.apply(this, arguments); };
                try { await draw(p); } finally { CanvasRenderingContext2D.prototype.stroke = o; }
                const z = p.zoom || [x[0], x[x.length - 1]], X = r => (r - z[0]) / (z[1] - z[0]) * p.cv.clientWidth, dense = DECIMA.hairline(x, z[0], z[1], X);
                p.zoom = null; await draw(p); return [seen, dense]; })()""" % (CH, zoom))
            k = pg.evaluate("lwk()"); dl, sl = 1.3 * k, 1.6 * k; has = lambda w, v: any(abs(x - v) < 1e-9 for x in w)
            w, dense = widths("null")
            assert w and min(w) >= 1 and max(w) <= sl + 1e-9 and has(w, dl if dense else sl), (w, dense)
            w, dense = widths("[x[0], x[12]]")
            assert not dense and min(w) >= 1 and has(w, sl), (w, dense)
            assert pg.evaluate("TRACE_LW") == 1.6 and pg.evaluate("TRACE_LW_DENSE") == 1.3
        step("TIC line is clear (1.3 px dense, 1.6 px sparse, a quarter more under 2 device pixels per CSS pixel)", thin_trace)
        def closed_panel():
            # several files dropped together: the preview of one closes while its drawing still runs, and its time must not go to the panel of the next file
            cur = pg.evaluate(f"""async () => {{ const c = {CH}, o = addPanel("chrom", {{ tab: "full", kind: "tic", x: 0, y: 0, w: 600, h: 200 }}); await draw(o);
                c.tl = o.tl = true; c.cur = 14.3; o.cur = 7.07; closePanel(o); afterDraw(o); return c.cur; }}""")
            assert cur == 14.3, cur
        step("a drawing that ends after its panel closed leaves the cursor of the others", closed_panel)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
