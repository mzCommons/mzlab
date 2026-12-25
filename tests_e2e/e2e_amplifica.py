"""«Amplify region…» of a spectrum panel (and, at the end, of a chromatogram) (amplifica.js): the right-click entry gives the factors, a drag chooses the stretch (not a zoom), the bars inside
it are drawn taller with «×N» over them, while the measured numbers (hover box, data export) stay as they are; the image description and the info sheet
name the stretch, the panel record keeps it, one undo step takes it away, Esc drops a waiting factor, the keyboard types the stretch, and «Remove
amplification» clears it. Synthetic files only."""
# covers: mzlab/web/amplifica.js, mzlab/web/grafici.js, mzlab/web/picchi.js, mzlab/web/eventi.js, mzlab/web/explore.js, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth
step = steps = Steps()
D = synth("amplifica")
SPEC = "E.panels.find(p=>p.type==='spec'&&p._a)"
SHOTS = os.environ.get("MZLAB_SHOTS")              # a folder: the before/after pictures of the PR
r = Run(port=8977, wd="/tmp/wd_amplifica")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000}); pg.set_input_files("#pick", [str(D / "B_FullMass-t0.mzML")])
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=1"); pg.click("text=Load data"); wait_for_js(pg, "E.files.length>=1"); ready(pg)
        pg.evaluate(f"(()=>{{const p={SPEC};p.r0=14.25;p.r1=14.35;E.active=p;return draw(p)}})()"); ready(pg)
        wait_for_js(pg, "!!window.AMPLI")
        def ctx(kbd=False):
            pg.evaluate(f"(()=>{{const p={SPEC},a=p._a;window.__c={{view:'spec',p,a,m:a.data[0].d.mz[0],has:true,pol:1,lab:'',e:{{clientX:300,clientY:300,kbd:{'true' if kbd else 'false'},preventDefault(){{}}}},px:300,py:300}}}})()")
        def menu_ids():
            ctx(); pg.evaluate("menu({preventDefault(){},clientX:50,clientY:50},AZIONI.forContext(__c))")
            out = pg.evaluate("[...document.querySelectorAll('#ctx [data-azione]')].map(d=>[d.dataset.azione,d.textContent.trim()])"); pg.evaluate("document.querySelector('#ctx').hidden=true"); return dict(out)
        # the stretch: the middle third of the visible m/z axis, and the measured heights before anything is amplified
        st = pg.evaluate(f"(()=>{{const a={SPEC}._a,w=(a.x1-a.x0)/3;return {{a:a.x0+w,b:a.x1-w,y:[...a.data[0].d.y],mz:[...a.data[0].d.mz]}}}})()")
        inside = [i for i, m in enumerate(st["mz"]) if st["a"] <= m <= st["b"] and st["y"][i] > 0]
        assert inside, "the synthetic spectrum has peaks in the middle third"
        pix = lambda: pg.evaluate(f"(()=>{{const p={SPEC},a=p._a,c=p.cv,g=c.getContext('2d'),s=c.width/c.clientWidth,x=Math.round(a.X({st['a']})*s),w=Math.round((a.X({st['b']})-a.X({st['a']}))*s);return [...g.getImageData(x,0,w,c.height).data].reduce((t,v)=>t+v,0)}})()")
        before = pix()
        if SHOTS: pg.locator(".pnl.spec").first.screenshot(path=os.path.join(SHOTS, "amplify-before.png"))
        def entry():
            ids = menu_ids(); assert ids.get("spec.amplify") == "Amplify region…", ids; assert "spec.amplifyOff" not in ids, ids
            ctx(); pg.evaluate("AZIONI.run('spec.amplify', __c)"); wait_for_js(pg, "!document.querySelector('#ctx').hidden&&document.querySelector('#ctx').innerText.includes('×10')")
            rows = pg.evaluate("[...document.querySelectorAll('#ctx > div')].map(d=>d.textContent.trim()).filter(Boolean)"); assert rows[:4] == ["×2", "×5", "×10", "×20"] and "Other factor…" in rows[4], rows
            pg.locator("#ctx > div", has_text="×10").first.click(); wait_for_js(pg, f"{SPEC}._ampPick===10")
        step("the menu entry offers ×2, ×5, ×10, ×20 and another factor", entry)
        def drag():
            box = pg.evaluate(f"(()=>{{const p={SPEC},a=p._a,r=p.cv.getBoundingClientRect();return {{x0:r.left+a.X({st['a']}),x1:r.left+a.X({st['b']}),y:r.top+a.H/2}}}})()")
            pg.mouse.move(box["x0"], box["y"]); pg.mouse.down(); pg.mouse.move((box["x0"] + box["x1"]) / 2, box["y"], steps=4); pg.mouse.move(box["x1"], box["y"], steps=4); pg.mouse.up(); ready(pg)
            amp = pg.evaluate(f"{SPEC}.amp"); assert len(amp) == 1 and amp[0]["k"] == 10 and abs(amp[0]["a"] - st["a"]) < 0.05 * (st["b"] - st["a"]) and abs(amp[0]["b"] - st["b"]) < 0.05 * (st["b"] - st["a"]), amp
            assert pg.evaluate(f"{SPEC}.zoom") is None and not pg.evaluate(f"{SPEC}._ampPick"), "the drag chose the stretch, it did not zoom"
        step("a drag on the spectrum chooses the stretch instead of zooming", drag)
        def drawn():
            assert pix() != before, "the stretch is drawn differently"
            assert pg.evaluate(f"[...{SPEC}._a.data[0].d.y]") == st["y"], "the measured intensities are untouched"
            v = pg.evaluate(f"(()=>{{const p={SPEC};return AMPLI.view(p,p._a.data[0]).d.y}})()")
            assert all(abs(v[i] - 10 * st["y"][i]) < 1e-6 * max(1, st["y"][i]) for i in inside) and all(v[i] == st["y"][i] for i, m in enumerate(st["mz"]) if not (amp_a() <= m <= amp_b())), "×10 inside, ×1 outside"
            if SHOTS: pg.locator(".pnl.spec").first.screenshot(path=os.path.join(SHOTS, "amplify-after.png"))
        amp_a = lambda: pg.evaluate(f"{SPEC}.amp[0].a"); amp_b = lambda: pg.evaluate(f"{SPEC}.amp[0].b")
        step("the bars inside are drawn ×10, the measured numbers stay", drawn)
        def exports():
            sh = pg.evaluate(f"plotSheets({SPEC})"); data = sh[0]["rows"]
            assert [row[1] for row in data[:len(st['y'])]] == st["y"], "the data sheet holds the measured intensities"
            meta = {str(r0[0]["v"] if isinstance(r0[0], dict) else r0[0]): r0[1] for r0 in sh[1]["rows"] if len(r0) > 1}
            assert "×10" in meta.get("Amplified stretches", "") and "as measured" in meta["Amplified stretches"], meta
            desc = dict(pg.evaluate(f"plotMeta({SPEC})"))["Description"]; assert "×10" in desc and "display only" in desc, desc
            assert pg.evaluate(f"panelRec({SPEC}).amp[0].k") == 10, "the session keeps the stretch"
        step("data sheet unamplified, info sheet, image description and session name the stretch", exports)
        def undo():
            pg.evaluate("HISTORY.undo()"); ready(pg); assert not pg.evaluate(f"{SPEC}.amp"), "one undo step"
            assert pix() == before, "back to the measured drawing"
        step("one undo step takes the stretch away", undo)
        def esc():
            pg.evaluate(f"{SPEC}._ampPick=5"); pg.evaluate(f"draw({SPEC})"); ready(pg); pg.keyboard.press("Escape"); wait_for_js(pg, f"!{SPEC}._ampPick")
        step("Esc drops a waiting factor", esc)
        def keyboard():
            ctx(True); pg.evaluate("AZIONI.run('spec.amplify', __c)"); wait_for_js(pg, "!document.querySelector('#ctx').hidden&&document.querySelector('#ctx').innerText.includes('×5')")
            pg.locator("#ctx > div", has_text="×5").first.click(); wait_for_js(pg, "document.querySelector('#askdlg').open")
            pg.fill("#askin", f"{st['a']:.1f}-{st['b']:.1f}"); pg.click("#askok"); wait_for_js(pg, f"({SPEC}.amp||[]).length===1")
            assert pg.evaluate(f"{SPEC}.amp[0].k") == 5
        step("from the keyboard the stretch is typed", keyboard)
        def off():
            ids = menu_ids(); assert ids.get("spec.amplifyOff") == "Remove amplification", ids
            ctx(); pg.evaluate("AZIONI.run('spec.amplifyOff', __c)"); ready(pg); assert not pg.evaluate(f"{SPEC}.amp")
        step("«Remove amplification» clears it", off)
        # the same entry on a chromatogram: the stretch is a time, the trace is drawn taller there, the measured numbers stay
        CH = "E.panels.find(p=>p.type==='chrom'&&p._a)"
        def ctxc(kbd=False):
            pg.evaluate(f"(()=>{{const p={CH},a=p._a;window.__c={{view:'chrom',p,a,x:a.x0,has:false,e:{{clientX:300,clientY:300,kbd:{'true' if kbd else 'false'},preventDefault(){{}}}},px:300,py:300}}}})()")
        def trace_amp():
            wait_for_js(pg, f"!!{CH}"); pg.evaluate(f"(()=>{{const p={CH};E.active=p;p.el.setAttribute('data-shot','chrom')}})()")
            ct = pg.evaluate(f"(()=>{{const a={CH}._a,s=a.sr[0],w=(a.x1-a.x0)/3;return {{a:a.x0+w,b:a.x1-w,y:[...s.y],x:[...s.x]}}}})()")
            inn = [i for i, x in enumerate(ct["x"]) if ct["a"] <= x <= ct["b"] and ct["y"][i] > 0]; assert inn, "the synthetic chromatogram has signal in the middle third"
            cpix = lambda: pg.evaluate(f"(()=>{{const p={CH},a=p._a,c=p.cv,g=c.getContext('2d'),s=c.width/c.clientWidth,x=Math.round(a.X({ct['a']})*s),w=Math.round((a.X({ct['b']})-a.X({ct['a']}))*s);return [...g.getImageData(x,0,w,c.height).data].reduce((t,v)=>t+v,0)}})()")
            cb = cpix()
            if SHOTS: pg.locator("[data-shot=chrom]").first.screenshot(path=os.path.join(SHOTS, "amplify-chrom-before.png"))
            ctxc(); ids = dict(pg.evaluate("(()=>{menu({preventDefault(){},clientX:50,clientY:50},AZIONI.forContext(__c));const o=[...document.querySelectorAll('#ctx [data-azione]')].map(d=>[d.dataset.azione,d.textContent.trim()]);document.querySelector('#ctx').hidden=true;return o})()"))
            assert ids.get("spec.amplify") == "Amplify region…" and "spec.amplifyOff" not in ids, ids
            ctxc(); pg.evaluate("AZIONI.run('spec.amplify', __c)"); wait_for_js(pg, "!document.querySelector('#ctx').hidden&&document.querySelector('#ctx').innerText.includes('×10')")
            pg.locator("#ctx > div", has_text="×10").first.click(); wait_for_js(pg, f"{CH}._ampPick===10")
            box = pg.evaluate(f"(()=>{{const p={CH},a=p._a,r=p.cv.getBoundingClientRect();return {{x0:r.left+a.X({ct['a']}),x1:r.left+a.X({ct['b']}),y:r.top+a.H/2}}}})()")
            pg.mouse.move(box["x0"], box["y"]); pg.mouse.down(); pg.mouse.move((box["x0"] + box["x1"]) / 2, box["y"], steps=4); pg.mouse.move(box["x1"], box["y"], steps=4); pg.mouse.up(); ready(pg)
            amp = pg.evaluate(f"{CH}.amp"); assert amp and len(amp) == 1 and amp[0]["k"] == 10 and abs(amp[0]["a"] - ct["a"]) < 0.05 * (ct["b"] - ct["a"]), amp
            assert pg.evaluate(f"{CH}.zoom") is None and pg.evaluate(f"{CH}.sel") is None, "the drag chose the stretch: no zoom, no selection"
            assert cpix() != cb, "the stretch is drawn differently"
            ys = pg.evaluate(f"(()=>{{const s={CH}._a.sr[0];return {{y:[...s.y],ym:[...s.ym],ys:[...s.ys]}}}})()"); a0, b0 = amp[0]["a"], amp[0]["b"]
            assert ys["y"] == ct["y"] and ys["ym"] == ct["y"], "the measured intensities are untouched"
            assert all(abs(ys["ys"][i] - 10 * ct["y"][i]) < 1e-6 * max(1, ct["y"][i]) for i in range(len(ct["x"])) if a0 <= ct["x"][i] <= b0) and all(ys["ys"][i] == ct["y"][i] for i in range(len(ct["x"])) if not (a0 <= ct["x"][i] <= b0)), "×10 inside, ×1 outside"
            if SHOTS: pg.locator("[data-shot=chrom]").first.screenshot(path=os.path.join(SHOTS, "amplify-chrom-after.png"))
            sh = pg.evaluate(f"plotSheets({CH})"); top = max(ct["y"][i] for i in inn)
            nums = [v for r0 in sh[0]["rows"] for v in r0 if isinstance(v, (int, float))]; assert nums and all(abs(v - 10 * top) > 1e-6 * top for v in nums), "the data sheet holds measured intensities"
            desc = dict(pg.evaluate(f"plotMeta({CH})"))["Description"]; assert "×10" in desc and "min" in desc and "display only" in desc, desc
            assert pg.evaluate(f"panelRec({CH}).amp[0].k") == 10, "the session keeps the stretch"
            pg.evaluate("HISTORY.undo()"); ready(pg); assert not pg.evaluate(f"{CH}.amp"), "one undo step"; assert cpix() == cb, "back to the measured drawing"
        step("a chromatogram: the entry, the drag, the trace drawn ×10, data and description as measured, one undo", trace_amp)
        def review_notes():
            # the copy of the drawn heights is tied to the time values, and is still reused when they are the same
            v = pg.evaluate("""() => { const p = { type: "chrom", amp: [{ a: 1, b: 2, k: 10 }] }, y = new Float64Array([1, 1, 1, 1]), x1 = [0.5, 1.5, 1.6, 2.5], x2 = [1.5, 2.5, 3.5, 4.5];       // x1b is a new array with the same times, as an aligned trace gets at every redraw
              const a = AMPLI.trace(p, { x: x1 }, y), a2 = AMPLI.trace(p, { x: [...x1] }, y), b = AMPLI.trace(p, { x: x2 }, y); return [[...a], a === a2, [...b]]; }""")
            assert v[0] == [1, 10, 10, 1] and v[1] and v[2] == [10, 1, 1, 1], v
            # the file under the pointer is chosen on the measured heights, not on the amplified ones
            k = pg.evaluate("""() => { const sr = [{ k: 7, x: [0, 1], ys: [100, 100], ym: [1, 1] }, { k: 8, x: [0, 1], ys: [50, 50], ym: [5, 5] }];
              const cur = E.cur; E.cur = -1; try { return nearestFile({ type: "chrom", _a: { sr } }, 0.5); } finally { E.cur = cur; } }""")
            assert k == 8, k
            # a factor that is armed cancels a pending noise or background pick: the next drag is its stretch
            pg.evaluate(f"(()=>{{const p={CH};p._pickNoise={{id:1}};p._pickIbk=true}})()")
            ctxc(); pg.evaluate("AZIONI.run('spec.amplify', __c)"); wait_for_js(pg, "!document.querySelector('#ctx').hidden&&document.querySelector('#ctx').innerText.includes('×10')")
            pg.locator("#ctx > div", has_text="×10").first.click(); wait_for_js(pg, f"{CH}._ampPick===10")
            assert pg.evaluate(f"[{CH}._pickNoise, {CH}._pickIbk]") == [None, False]
            pg.keyboard.press("Escape"); wait_for_js(pg, f"!{CH}._ampPick")
        step("review notes: cache tied to the times, measured heights pick the file, arming cancels a pending range pick", review_notes)
        def clean():
            bad = [x for x in r.errs if x[0] != "console.warning"]; assert not bad, bad[:3]
        step("no console error", clean)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
