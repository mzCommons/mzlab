"""Gradient and analog traces: the Method window has no gradient section (and no way to enter one) for a file without a gradient (mzML files never have one),
the file lists its pressure trace, the overlays of the TIC; the answers of api/analog and api/gradient."""
# covers: mzlab/web/registro-serie.js, mzlab/web/gradiente.js, mzlab/analog.py
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_gradiente.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = HERE / "shots" / "gradiente_tmp"; D.mkdir(parents=True, exist_ok=True)
F = D / "GRAD_t0.mzML"; ds.full_scan(F, 0, np.random.default_rng(3), pressure=True)
r = Run(port=8865, wd="/tmp/wd_gradiente")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(F)]); pg.wait_for_selector("#pick", state="attached")
        pg.click("text=Load data"); ready(pg)
        def listed():
            a = pg.evaluate("E.files[0].analog"); assert len(a) == 1 and a[0]["kind"] == "pressure" and a[0]["unit"] == "pascal" and a[0]["n"] == 6000, a
            j = pg.evaluate("(async () => await (await fetch('api/analog?k=0&i=%d&n=300')).json())()" % a[0]["i"])
            assert j["unit"] == "bar" and "unit_note" not in j and abs(np.interp(1.0, j["t"], j["y"]) - 278) < 12, j
        step("the file lists its pressure trace, in bar, with no unit note", listed)
        def section():
            pg.click("#np-method"); pg.wait_for_selector("#bigdlg[open]")
            assert not pg.query_selector("#grad-sec") and not pg.query_selector("#grad-new") and not pg.query_selector("#grad-course")
            assert pg.evaluate("(async () => (await GRADIENTE.get(E.files[0])))()") is None
            assert pg.evaluate("typeof GRADIENTE.set + typeof GRADIENTE.bind") == "undefinedundefined"
        step("Method window: no gradient section and no way to enter one", section)
        TIC = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full'&&p.kind==='tic')"
        def ctx_items():
            pg.evaluate(f"(()=>{{const p={TIC};p.el.scrollIntoView({{block:'center'}})}})()"); frames(pg, 3)
            b = pg.evaluate(f"(()=>{{const p={TIC},r=p.cv.getBoundingClientRect();return [r.left+p._a.X(10),r.top+r.height*0.5]}})()")
            pg.mouse.click(b[0], b[1], button="right"); pg.wait_for_selector("#ctx:not([hidden])")
            labs = pg.evaluate("[...document.querySelectorAll('#ctx [role^=menuitem]')].map(e=>e.textContent)")
            pg.keyboard.press("Escape"); return labs
        def no_entry():
            pg.evaluate("{const d=Q('#bigdlg'); if (d.open) d.close()}"); frames(pg, 2)
            ctx_items(); pg.evaluate("(() => { const m = document.querySelector('#ctx [data-azione=\"menu.more\"]'); if (m) m.click(); })()")      # a full menu: grey rows go first under «More»
            row = pg.evaluate("(() => { const d = document.querySelector('#ctx [data-azione=\"chrom.grad\"]'); return d && [d.getAttribute('aria-disabled'), d.title]; })()")
            assert row == ["true", "No gradient for the files of this chart"], row      # the entry stays, grey with the reason (NEEDS gradHere)
        step("right click on a chromatogram without a gradient: the gradient entry is grey with the reason", no_entry)
        def entry():
            # the engine route is still there: a gradient it holds for the file (as a .dam would give) is drawn
            pg.evaluate("(async () => { await post('api/gradient', {k: 0, model: {source: 'dam', points: [{t:0,b:10},{t:2,b:10},{t:12,b:60},{t:15,b:70},{t:20,b:100},{t:25,b:100},{t:25.1,b:10},{t:30,b:10}]}}); GRADIENTE.forget(); })()")
            pg.evaluate("redrawAll()"); ready(pg)
            labs = ctx_items(); assert any("Show gradient" in l for l in labs), labs
            pg.evaluate(f"(()=>{{const p={TIC};p.cv.dispatchEvent(new MouseEvent('contextmenu',{{bubbles:true,clientX:300,clientY:300}}))}})()")
            pg.click("#ctx [role=menuitemcheckbox]:has-text('gradient')"); ready(pg)
            assert pg.evaluate(f"{TIC}.overlay") == "grad"
            assert pg.evaluate("palette = BARRA.commands.find(c=>c.id==='gradient'); !!palette && palette.visible()")
        step("the entry appears with a gradient and turns the overlay on (and the palette has it)", entry)
        def reading():
            b = pg.evaluate(f"GRADIENTE.reading({TIC}, 11.5).b"); assert abs(b - 57.5) < 1e-6, b
            assert pg.evaluate("window.MARG_R") >= 40 and pg.evaluate(f"{TIC}._a.grad") is True
            pg.evaluate(f"(()=>{{{TIC}.cur=11.5;cursorLine({TIC})}})()")
            assert "57.5" in pg.evaluate(f"{TIC}.ch.getAttribute('aria-valuetext')")
        step("right axis, %B at 11.5 min and in the cursor reading", reading)
        def title_inside():
            # the rotated axis title (baseline + ascent to the right) must lie inside the canvas, right of the tick labels
            r = pg.evaluate(f"(()=>{{const p={TIC},a=p._a,fp=12*fz(),L=GRADIENTE.rightLayout(['0','25','50','75','100'],fp),g=p.cv.getContext('2d');g.font=fpx(12);return {{W:a.W,mr:window.MARG_R,need:GRADIENTE.needR(p),right:a.W-L.r+L.titleX+.8*fp,left:a.W-L.r+L.titleX-.2*fp,ticks:a.W-L.r+7+g.measureText('100').width}}}})()")
            assert r["mr"] >= r["need"] and r["right"] <= r["W"], r
            assert r["left"] >= r["ticks"], r
        step("the right axis title lies inside the panel and clear of the tick labels", title_inside)
        def aligned():
            pg.evaluate("addPanel('chrom',{tab:'full',kind:'pda'})"); ready(pg)
            LN = "E.panels.filter(p=>p.type==='chrom'&&p.tab==='full')"
            for w, h in ((1280, 2200), (1440, 2200), (1680, 2200), (1024, 1366)):
                pg.set_viewport_size({"width": w, "height": h}); ready(pg)
                e = pg.evaluate(f"{LN}.map(p=>{{const r=p.cv.getBoundingClientRect(),a=p._a;return [r.left+a.X(a.x0),r.left+a.X(a.x1)]}})")
                assert len(e) == 2 and abs(e[0][0] - e[1][0]) <= 1 and abs(e[0][1] - e[1][1]) <= 1, (w, e)
        step("TIC with %B and PDA without keep the same plot edges (1280/1440/1680/iPad)", aligned)
        def delay():
            pg.evaluate(f"{TIC}.gdelay = 1; draw({TIC})"); ready(pg)
            r = pg.evaluate(f"GRADIENTE.reading({TIC}, 12.5)"); assert abs(r["b"] - 61.6666667) < 1e-4 and abs(r["bcol"] - 57.5) < 1e-6, r
        step("a delay of 1.0 min moves the reading at the column", delay)
        def saved():
            pg.evaluate("uiSave(true)"); wait_for_js(pg, "!!NB.ui")
            u = pg.evaluate("NB.ui.panels.filter(q=>q.overlay).map(q=>[q.overlay,q.gdelay])"); assert u == [["grad", 1]], u
            assert pg.evaluate("typeof GRADIENTE.exportState") == "undefined"
        step("overlay and delay are saved with the session", saved)
        def pdadelay():
            j = pg.evaluate("(async () => (await (await fetch('api/delay?k=0')).json()).delay)()")
            assert j and abs(j["delay"]) < 0.03 and j["peaks"] >= 1, j
        step("the PDA-mass delay is measured by the server", pdadelay)
        def kind_press():
            pg.evaluate("{const d=Q('#bigdlg'); if (d.open) d.close()}")
            pg.evaluate("addPanel('chrom',{tab:'full',kind:'press'})"); ready(pg)
            P = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full'&&p.kind==='press')"
            opts = pg.evaluate(f"[...{P}.el.querySelectorAll('.can-row[data-kind]')].map(o=>o.getAttribute('aria-label'))"); assert "Pump pressure" in opts, opts
            v = pg.evaluate(f"(()=>{{const a={P}._a;return {{n:a.sr.length,unit:a.sr[0].unit,y1:a.sr[0].y[a.sr[0].x.findIndex(t=>t>=1)],lab:{P}.leg.textContent+{P}.corrbar.textContent}}}})()")
            assert v["n"] == 1 and v["unit"] == "bar" and abs(v["y1"] - 278) < 12 and "10 times" not in v["lab"], v
            e = pg.evaluate(f"(()=>{{const q={P}, o=E.panels.find(p=>p.type==='chrom'&&p.tab==='full'&&p.kind==='tic'), r=q.cv.getBoundingClientRect(), s=o.cv.getBoundingClientRect();return [r.left+q._a.X(q._a.x0)-(s.left+o._a.X(o._a.x0)), r.left+q._a.X(q._a.x1)-(s.left+o._a.X(o._a.x1)), q._a.x0-o._a.x0, q._a.x1-o._a.x1]}})()")
            assert abs(e[0]) <= 1 and abs(e[1]) <= 1, e
        step("the pressure is in the chromatogram selector, in bar (no unit note: the file holds bar) and the shared axis", kind_press)
        def press_overlay():
            T2 = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full'&&p.kind==='tic')"
            pg.evaluate(f"{T2}.overlay='press'; redrawAll()"); ready(pg)
            assert pg.evaluate(f"{T2}._a.press") is True
            pg.evaluate(f"(()=>{{{T2}.cur=1.0;cursorLine({T2})}})()")
            assert "bar" in pg.evaluate(f"{T2}.ch.getAttribute('aria-valuetext')")
            pg.evaluate("{const c=BARRA.commands.find(c=>c.id==='pressure'); window.__v=!!c&&c.visible()}"); assert pg.evaluate("window.__v")
        step("pressure overlay on the TIC (exclusive with the gradient) and its palette command", press_overlay)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
