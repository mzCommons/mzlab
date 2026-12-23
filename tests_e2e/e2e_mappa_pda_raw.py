"""RT x nm map of the PDA of a Thermo .raw in the browser: the `thermo` module gives the optical detector to the engine, the map offers the PDA choice, draws the matrix with
the wavelength axis in nm, and the total absorbance is a UV trace. Synthetic file (tests/data/thermo_uv, written by crates/mzlab-lettori/tests/thermo_pda.rs), no laboratory data."""
# covers: mzlab/web/uv-spettro.js, mzlab/web/lr.js, mzlab/web/conversione.js
import sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
AXE = axe_path()
RUN = "axe.run(%s, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact, v.nodes.length]))"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_mappa_pda_raw.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8871, wd="/tmp/wd_mappa_pda_raw")
M = "E.panels.find(q=>q.type==='map')"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", str(ROOT / "tests/data/thermo_uv/uv_field.raw"))
        pg.click("text=Load data"); ready(pg)
        def offered():
            assert pg.evaluate("E.files[0].pda") is True
            pg.click(".hg button:has-text('map')"); ready(pg); wait_for_js(pg, "E.files[0]._pdaMap === true")
            wait_for_js(pg, f"!!{M}.el.querySelector('select[data-o=mapKind]')")
        step("the map offers MS / PDA for a .raw with the optical detector", offered)
        def drawn():
            pg.select_option(f"#{{}} select[data-o=mapKind]".replace("#{}", "body"), "pda"); ready(pg)
            wait_for_js(pg, f"{M}._a && {M}._a.map && {M}._a.mat && {M}._a.mat.nmz === 21")
            a = pg.evaluate(f"({{nrt: {M}._a.mat.nrt, mz0: {M}._a.mat.mz0, dmz: {M}._a.mat.dmz, mx: Math.max(...{M}._a.mat.v)}})")
            assert a["nrt"] == 40 and a["mz0"] == 200 and a["dmz"] == 5 and a["mx"] == 100, a
        step("choosing PDA draws the matrix: 40 times x 21 wavelengths, with the peak in it", drawn)
        def table():
            d = pg.evaluate(f"TDATI_P.data({M})"); t = pg.evaluate(f"TDATI_P.text({M})")
            assert d["head"][1:] == ["nm", "Absorbance (mAU)"] and len(d["rows"]) > 0, d["head"]
            assert any(abs(float(r[1]) - 260) <= 2 for r in d["rows"][:5]), d["rows"][:5]       # the strongest cells sit at the peak (200 + 60 nm)
            assert "nm" in t and "m/z" not in t, t
        step("the table of the data has RT, nm and mAU; the description speaks of wavelengths", table)
        def spectrum():
            v = pg.evaluate("fetch('api/uvspec?k=0&rt0=1&rt1=1').then(r => r.json())")
            top = max(range(len(v["nm"])), key=lambda i: v["mau"][i])
            assert v["nm"][top] == 260, v
        step("the UV spectrum at the top of the peak has its maximum at 260 nm", spectrum)
        def eic():
            pg.evaluate(M + ".cv.focus()"); pg.keyboard.press("f"); wait_for_js(pg, M + ".el.classList.contains('max')"); ready(pg)
            pg.evaluate(f"(() => {{ const p = {M}; p.stripMs = 'ms'; p.msTrace = 'xic'; p.msMz = 400.5; ctl(p); draw(p); }})()"); ready(pg)
            b = pg.evaluate(f"(() => {{ const p = {M}, b = p.cv.getBoundingClientRect(), a = p._a; return [b.x + a.X(1), b.y + a.H / 2]; }})()")
            pg.mouse.move(b[0] - 5, b[1]); pg.mouse.move(*b)
            wait_for_js(pg, f"{M}._mz?.msCh?.key.includes('xic|400.5|')")
            ppm = pg.evaluate("HR.prof(E.files[0], 1).tol")
            tol = float(pg.evaluate(f"{M}._mz.msCh.key").split("|")[2])
            assert abs(tol - 400.5 * ppm * 1e-6) < 1e-9 and pg.evaluate(f"Math.max(...{M}._mz.msCh.y)") > 0, tol      # not the 0.5 Da of a quadrupole
            assert pg.evaluate(f"{M}._msLog.at(-1)").find(f"± {ppm} ppm") > 0, pg.evaluate(f"{M}._msLog")
            pg.keyboard.press("f"); ready(pg)
        step("the EIC strip of a high-resolution file uses its ppm, stated in the log", eic)
        def zoomed():
            pg.evaluate(f"(() => {{ const p = {M}; p.zoom = [0.5, 1.5]; p.zoomY = [220, 300]; draw(p); }})()"); ready(pg)
            lbl = pg.evaluate(f"zoomBar({M}).title")
            assert "λ 220-300 nm" in lbl and "m/z" not in lbl, lbl
            pg.evaluate(f"(() => {{ const p = {M}; p.zoom = p.zoomY = null; draw(p); }})()"); ready(pg)
        step("the zoom range of the map is in nm", zoomed)
        def reloaded():
            pg.evaluate(f"(() => {{ const p = {M}; p.msOffset = 0.05; draw(p); }})()"); ready(pg)
            from lib_saved import saved; saved(pg); pg.reload(); wait_for_js(pg, f"typeof E !== 'undefined' && {M}?._a?.mat?.nmz === 21", 90000); ready(pg)
            v = pg.evaluate(f"(() => {{ const p = {M}; return [p.mapKind, p.stripMs, p.msTrace, p.msMz, p.msOffset, p.el.querySelector('select[data-o=mapKind]')?.value]; }})()")
            assert v == ["pda", "ms", "xic", 400.5, 0.05, "pda"], v
        step("after a reload the map is still the PDA one, with its MS strip", reloaded)
        def axe():
            if not AXE: steps.append(("axe-core not available (SKIP)", "ok")); return
            pg.add_script_tag(path=AXE)
            v = pg.evaluate(RUN % "'#dpanels'"); assert not v, v
        step("axe-core: no serious or critical violation on the PDA map panel", axe)
    r.close()
    # the same file cut after its scans (#7074): it opens, and its row and its chip say that the detector is lost, never that scans are missing
    cut = Path(tempfile.mkdtemp(prefix="pdacut_")) / "uv_cut.raw"; b = (ROOT / "tests/data/thermo_uv/uv_field.raw").read_bytes(); cut.write_bytes(b[:len(b) * 9 // 10])
    r = Run(port=8872, wd="/tmp/wd_mappa_pda_cut")
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", str(cut))
        def said():
            wait_for_js(pg, "CONVROWS.rows.length === 1 && CONVROWS.rows[0].state === 'done'", 60000)
            t = pg.evaluate("CONVROWS.label(CONVROWS.rows[0])")
            assert "20 scans" in t and "1 detector of the file" in t and "all the scans are read" in t and "Read " not in t, t
            tip = pg.locator("[data-partial]").first.get_attribute("title")
            assert "1 detector of the file" in tip and "ends before the rest" not in tip, tip
        step("a .raw cut before its diode array opens and says that a detector is lost", said)
        def scans():
            pg.click("text=Load data"); ready(pg)
            assert pg.evaluate("[E.files.length, !!E.files[0].pda]") == [1, False]
        step("its scans are read, without the PDA", scans)
        if os.environ.get("SHOT"): pg.screenshot(path=os.environ["SHOT"])
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
