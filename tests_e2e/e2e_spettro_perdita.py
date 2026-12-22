"""Neutral loss on the spectrum (#5717): a drag between two peaks with the ruler on is a measure with a live signed Δm/z, the Enter key on the focused peak is
the click, the line after the scan line names the candidate losses with a signed ppm (charge from the menu), and «Related ions» lists the hypotheses of an MS1 ion.
The numbers come from the engine route `api/ricerca` (mz-match/1); here they are asked with known values (H2O, CO2, SO3, HCl, z = 2, unknown charge)."""
# covers: mzlab/web/spettro-perdita.js, mzlab/web/spettro.js, mzlab/web/eventi.js, mzlab/web/peak-info.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_spettro_perdita.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("spettroperdita")
r = Run(port=8871, wd="/tmp/wd_spettroperdita")
S1 = "(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full');return E.panels.find(p=>p.type==='spec'&&p.link===c.id)})()"
def ask(pg, body):
    return pg.evaluate("(b)=>fetch('api/ricerca',{method:'POST',body:JSON.stringify(b)}).then(r=>r.json())", body)
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2); ready(pg)
        pg.evaluate(f"{S1}.el.scrollIntoView({{block:'center'}})"); frames(pg, 3)
        def engine():
            hr = {"hr": True, "tol_mda": 3, "tol_ppm": 5, "pol": "+", "z": 1}
            for x, f in [(-18.0106, "H2O"), (43.9898, "CO2"), (79.9568, "SO3"), (35.9767, "HCl")]:
                a = ask(pg, {"x": x, **hr}); ids = [h["formula"] for h in a["hits"] if h["kind"] == "loss"]
                assert ids == [f], (x, a)
            a = ask(pg, {"x": -9.0053, **{**hr, "z": 2}}); assert [h["formula"] for h in a["hits"]] == ["H2O"] and a["z"] == 2, a
            a = ask(pg, {"x": 18.0106, **{**hr, "z": 0}}); assert a["hits"] == [] and a["z"] is None and a["reason"] == "charge_unknown", a
            a = ask(pg, {"x": 18.0106, **{k: v for k, v in hr.items() if k != "z"}}); assert "formula" not in str(a["hits"]), "no charge: the old answer"
        step("the engine route names the usual losses, honours z = 2 and keeps Δm/z alone for an unknown charge", engine)
        def two_peaks():
            return pg.evaluate(f"""() => {{
                const s={S1}, a=s._a, d=a.data[0].d, r=s.cv.getBoundingClientRect(), ix=[];
                for (let j=0;j<d.mz.length;j++) if (d.mz[j]>=a.x0&&d.mz[j]<=a.x1&&d.y[j]>0) ix.push(j);
                ix.sort((u,v)=>d.y[v]-d.y[u]); const k=ix.find(q=>Math.abs(a.X(d.mz[q])-a.X(d.mz[ix[0]]))>40); const [i,j]=[ix[0],k].sort((u,v)=>d.mz[u]-d.mz[v]);
                return {{a:d.mz[i], b:d.mz[j], xa:r.left+a.X(d.mz[i]), xb:r.left+a.X(d.mz[j]), y:r.top+a.H-M.b-12}};
            }}""")
        def drag():
            pg.evaluate(f"{S1}.rul = true; draw({S1})"); ready(pg)
            t = two_peaks(); assert abs(t["xb"] - t["xa"]) > 8, t
            pg.mouse.move(t["xa"], t["y"]); pg.mouse.down(); pg.mouse.move((t["xa"] + t["xb"]) / 2, t["y"]); pg.mouse.move(t["xb"], t["y"])
            live = pg.evaluate(f"{S1}.rd.textContent"); assert "m/z" in live and ("+" in live or "\u2212" in live), live
            pg.mouse.up(); wait_for_js(pg, f"!!({S1}.meas && {S1}.meas.list.length)")
            m = pg.evaluate(f"{S1}.meas"); assert m and len(m["list"]) == 1, m
            assert abs((m["list"][0]["b"] - m["list"][0]["a"]) - (t["b"] - t["a"])) < 1e-6, (m, t)
            wait_for_js(pg, f"!!{S1}.leg.querySelector('.sp-loss')", 20000)
            line = pg.evaluate(f"{S1}.leg.querySelector('.sp-loss').textContent"); assert "m/z" in line, line
            assert pg.evaluate(f"{S1}.zoom") is None, "a drag with the ruler on is a measure, not a zoom"
        step("a drag between two peaks with the ruler on is a measure with a live signed Δm/z and the line says it", drag)
        def key():
            pg.evaluate(f"{S1}.meas = null; {S1}.rul = true; draw({S1})"); ready(pg)
            scan = pg.evaluate(f"{S1}.si"); pg.evaluate(f"{S1}.cv.focus()"); pg.keyboard.press("ArrowRight"); pg.keyboard.press("Enter")
            assert pg.evaluate(f"{S1}.meas && {S1}.meas.ref") is not None, "Enter on the focused peak starts the measure"
            pg.keyboard.press("ArrowRight"); pg.keyboard.press("Enter")
            assert pg.evaluate(f"{S1}.meas.list.length") == 1, "the second Enter ends it"
            hold(pg, 400); ready(pg); assert pg.evaluate(f"[{S1}.si, {S1}.meas.list.length]") == [scan, 1], "the arrows walk the peaks: the scan stays, so the measure stays"
        step("Enter on the focused peak is the click of the ruler", key)
        def once():
            state = lambda: pg.evaluate(f"[{S1}.si, {S1}._pk ? {S1}._pk.m : null]")
            def press(key):
                a = state(); pg.keyboard.press(key); ready(pg); b = state(); return b[0] != a[0], b[1] != a[1]          # (the scan changed, the peak changed)
            pg.evaluate(f"{S1}.meas = null; {S1}.rul = false; draw({S1})"); ready(pg)
            box = pg.evaluate(f"(() => {{ const r = {S1}.cv.getBoundingClientRect(); return [r.left + r.width * 0.6, r.top + 25] }})()")
            pg.mouse.click(*box); ready(pg); pg.mouse.move(5, 5); assert pg.evaluate(f"document.activeElement === {S1}.cv")
            assert [press("ArrowRight"), press("ArrowRight"), press("ArrowLeft"), press("Shift+ArrowRight")] == [(True, False)] * 4, "after a click ← → change the scan only"
            assert [press("ArrowUp"), press("ArrowRight"), press("ArrowLeft")] == [(False, True)] * 3, "↑ takes a peak, then ← → walk the peaks only"
            pg.keyboard.press("Escape"); assert press("ArrowRight") == (True, False), "Esc gives the arrows back to the scan"
            pg.evaluate(f"{S1}.cv.blur()"); pg.keyboard.press("Tab"); pg.evaluate(f"{S1}.cv.focus()")
            assert [press("ArrowRight"), press("ArrowRight"), press("ArrowLeft")] == [(False, True)] * 3, "reached with Tab ← → walk the peaks only"
            cur = pg.evaluate(f"{S1}.si"); pg.keyboard.press("Space"); hold(pg, 400); assert pg.evaluate("!PLAY.p") and pg.evaluate(f"{S1}.si") == cur, "Space on a peak does not start the scan walk"
            pg.keyboard.press("Space"); pg.keyboard.press("Escape")
        step("an arrow key on the spectrum does one thing: the scan after a click, the peak after Tab, ↑ or ↓", once)
        def related():
            m = pg.evaluate(f"{S1}._a.data[0].d.mz[0]")
            assert not any("Related ions" in o for o in pg.evaluate(f"measMenu({S1}, {m}).map(o => o.label)")) or pg.evaluate(f"!!{S1}.rul||!!{S1}.meas"), "the menu row only with the ruler on"
            pg.evaluate(f"lossDo({S1}, L => L.related({S1}, {m}))")
            wait_for_js(pg, f"(()=>{{const b={S1}.el.querySelector('.sp-rel-body');return !!b&&b.textContent!=='Looking\u2026'}})()", 30000)
            assert pg.evaluate(f"!!{S1}.el.querySelector('.sp-rel')")
            pg.keyboard.press("Escape"); wait_for_js(pg, f"!{S1}.el.querySelector('.sp-rel')", 5000)
        step("Related ions opens a panel of hypotheses and Escape closes it", related)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
