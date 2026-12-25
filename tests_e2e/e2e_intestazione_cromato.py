"""Chromatogram: Smoothing and Log buttons in the panel bar, «Range» popover (m/z, RT) with a clear ×, «Correz.» menu with 4 entries and a file chooser."""
# covers: mzlab/web/xic-bordi.js, mzlab/web/pannelli.js, mzlab/web/fondo.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import ds, load
import json
import numpy as np
from pathlib import Path
D = HERE / "shots" / "intestaz_cromato_tmp"; D.mkdir(parents=True, exist_ok=True)
for t in (0, 60): ds.full_scan(D / f"B_FullMass-t{t}.mzML", t, np.random.default_rng(2026 + t))
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_intestazione_cromato.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8896, wd="/tmp/wd96")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(D / "B_FullMass-t0.mzML"), str(D / "B_FullMass-t60.mzML")])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); ready(pg)
        X, C = ".pnl.xic", ".pnl.chrom"
        XP = "E.panels.find(p=>p.type==='xic')"
        SH = f"(q=>{{const c=q.cv;return c.toDataURL().length+':'+c.toDataURL().slice(-200)}})(E.panels.find(p=>p.type==='xic'))"
        def smooth():
            b = bar_loc(pg, X, "smooth"); assert pg.locator("#pbar [data-a=smooth]").count() == 1 and b.locator("svg").count() == 1
            assert pg.locator(f'{X} .ctl [data-o=smooth]').count() == 0, "not in the left controls"
            assert b.get_attribute("aria-label") == "Smoothing" and b.get_attribute("aria-pressed") == "false" and "on" not in b.get_attribute("class").split()
            a = pg.evaluate(SH); b.click(); wait_for_js(pg, f"{XP}.smooth === true && {SH} !== {json.dumps(a)}")
            assert b.get_attribute("aria-pressed") == "true" and "on" in b.get_attribute("class").split() and pg.evaluate("E.panels.find(p=>p.type==='xic').smooth") is True
            assert pg.evaluate(SH) != a, "the trace changes"
            assert bar_loc(pg, C, "smooth").get_attribute("aria-pressed") == "false", "state per panel"
            bar_loc(pg, X, "smooth").click(); wait_for_js(pg, f"{XP}.smooth === false")
        step("Smoothing: right-hand button, aria-pressed, effect on the trace, per panel", smooth)
        def log():
            b = bar_loc(pg, X, "log"); assert pg.locator("#pbar [data-a=log]").count() == 1 and b.get_attribute("aria-label") == "Log scale" and b.get_attribute("title") == "Logarithmic scale" and b.get_attribute("aria-pressed") == "false"
            assert pg.locator(f'{X} [data-o=log]').count() == 0, "no checkbox any more"
            b.click(); wait_for_js(pg, f"{XP}.log === true")
            wait_for_js(pg, "document.querySelector('#pbar [data-a=log]').getAttribute('aria-pressed') === 'true'")      # the bar mirrors the state a frame later
            assert b.get_attribute("aria-pressed") == "true" and pg.evaluate("E.panels.find(p=>p.type==='xic').log") is True
            assert bar_loc(pg, C, "log").get_attribute("aria-pressed") == "false"
            bar_loc(pg, X, "log").click(); wait_for_js(pg, f"{XP}.log === false"); assert pg.evaluate("E.panels.find(p=>p.type==='xic').log") is False
            pg.click(f'{X} [data-a=cpar]'); assert pg.locator(f'{X} .cpop [data-o=log]').count() == 0, "log is not in the popover"; pg.click(f'{X} [data-a=cpar]')
        step("Log: right-hand button, out of the popover", log)
        def order():
            bar_loc(pg, X, "smooth"); n = pg.evaluate("[...document.querySelectorAll('#pbar [data-a]')].map(b=>b.dataset.a).join()")
            assert "smooth,log" in n and n.index("smooth") < n.index("iauto") and "dl" not in n, n   # groups: View (…, Smoothing, Log), Analyse (integration); download is in the panel header
        step("order: View (Smoothing, Log), Analyse (integration); download in the header", order)
        def rng():
            b = pg.locator(f'{X} [data-a=cpar]'); assert b.inner_text().strip() == "Range" and "on" not in b.get_attribute("class").split()
            assert pg.locator(f'{X} [data-a=rngx]').count() == 0
            b.click(); pg.wait_for_selector(f'{X} .cpop [data-o=rt0]')
            pg.fill(f'{X} .cpop [data-o=rt0]', "1"); pg.fill(f'{X} .cpop [data-o=rt1]', "5"); pg.press(f'{X} .cpop [data-o=rt1]', "Enter"); wait_for_js(pg, f"{XP}.zoom != null && !!document.querySelector('.pnl.xic [data-a=rngx]')")
            assert "on" in pg.get_attribute(f'{X} [data-a=cpar]', "class").split() and pg.locator(f'{X} [data-a=rngx]').count() == 1
            assert pg.evaluate("E.panels.find(p=>p.type==='xic').zoom") is not None
            pg.click(f'{X} [data-a=rngx]'); wait_for_js(pg, f"{XP}.zoom == null && !document.querySelector('.pnl.xic [data-a=rngx]')")
            assert pg.evaluate("E.panels.find(p=>p.type==='xic').zoom") is None and pg.locator(f'{X} [data-a=rngx]').count() == 0
            pg.click(f'{C} [data-a=cpar]'); pg.wait_for_selector(f'{C} .cpop [data-o=mz0]')
            pg.fill(f'{C} .cpop [data-o=mz0]', "300"); pg.fill(f'{C} .cpop [data-o=mz1]', "400"); pg.press(f'{C} .cpop [data-o=mz1]', "Enter"); wait_for_js(pg, "document.querySelector('.pnl.chrom [data-a=cpar]').classList.contains('on')")
            assert "on" in pg.get_attribute(f'{C} [data-a=cpar]', "class").split()
            pg.click(f'{C} [data-a=rngx]'); wait_for_js(pg, "(p=>p.mz0==null&&p.mz1==null)(E.panels.find(p=>p.type==='chrom'))")
            assert pg.evaluate("(p=>[p.mz0,p.mz1])(E.panels.find(p=>p.type==='chrom'))") == [None, None]
        step("Range: m/z and RT set and cleared, active state and ×", rng)
        def corr():
            pg.click(f'{X} [data-o=corr]'); wait_for_js(pg, "!document.querySelector('.pnl.xic .corrm').hidden")
            it = pg.locator(f'{X} .corrg[data-g="0"] .corri'); assert it.count() == 2, it.count()          # «Da un file»: none + the file
            assert pg.locator(f'{X} .corrg[data-g="1"] .corri').count() >= 3, "«From the background» in the same menu"
            assert pg.locator(f'{X} .corrm select').count() == 1, "one file chooser"
            assert pg.locator(f'{X} .corri', has_text="Subtract file").count() == 1
            assert all(len(t) < 60 for t in pg.locator(f'{X} .corri .sm').all_inner_texts()), "one-line hints"
            pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('.pnl.xic .corrm').hidden"); assert pg.evaluate("document.querySelector('.pnl.xic .corrm').hidden")
        step("Correction menu: from a file (2 entries, one file chooser) and from the background, Esc closes", corr)
        def pick():
            exp = pg.evaluate("(()=>{const r=SUBREF.autoFile('full');return r.label})()")
            pg.click(f'{X} [data-o=corr]'); wait_for_js(pg, "!document.querySelector('.pnl.xic .corrm').hidden")
            assert exp in pg.locator(f'{X} .corri', has_text="Subtract file").get_attribute("aria-label"), "default = reference of the session (t0)"
            assert pg.eval_on_selector(f'{X} .corrsel', "s=>s.selectedOptions[0].textContent") == exp
            other = pg.eval_on_selector(f'{X} .corrsel', "s=>[...s.options].find(o=>!o.selected).value")
            pg.select_option(f'{X} .corrsel', other); wait_for_js(pg, f"{XP}.bk === {int(other)}"); ready(pg)
            assert pg.evaluate("E.panels.find(p=>p.type==='xic').bk") == int(other)
            assert pg.locator(f'{X} .subchip').count() == 1 and "on" in pg.get_attribute(f'{X} [data-o=corr]', "class").split()
            assert pg.eval_on_selector(f'{X} .subchip', "c=>c.textContent").find(pg.evaluate(f"E.files[{other}].label")) >= 0, "the legend chip names the file"
            pg.click(f'{X} [data-o=corr]'); pg.locator(f'{X} .corrg[data-g="0"] .corri', has_text="None").click(); wait_for_js(pg, f"{XP}.bk === ''")
            assert pg.evaluate("E.panels.find(p=>p.type==='xic').bk") == ""
        step("Subtract file: default = session reference, choosing updates the chip", pick)
        def tlink():
            b = bar_loc(pg, C, "tlink"); assert b.get_attribute("aria-pressed") == "true" and "Link zoom and cursor" in b.get_attribute("aria-label")
            b.click(); wait_for_js(pg, "document.querySelector('#pbar [data-a=tlink]').getAttribute('aria-pressed') === 'false'"); assert "on" not in b.get_attribute("class").split(); b.click()
        step("chromatogram link button: own icon, label and aria-pressed", tlink)
        def follow():
            pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom');newSpec(c,5,5.2,E.cur)})()"); ready(pg); pg.wait_for_selector(".pnl.spec .ppair.fol:has(svg.plk)")
            S = ".pnl.spec"; fol = pg.locator(f'{S} .pnum + .ppair.fol:has(svg.plk)').first
            assert fol.locator("svg.plk").count() == 1 and fol.inner_text().strip().isdigit() and fol.get_attribute("aria-haspopup") == "menu" and "follows panel" in fol.get_attribute("aria-label")
            bb = fol.bounding_box(); assert bb["width"] >= 24 and bb["height"] >= 24 and len(fol.get_attribute("title")) <= 90, bb
            assert pg.locator(f'{S} .ctl .fol').count() == 0, "one follow control: the tag, not a toolbar button"
            fol.focus(); pg.keyboard.press("Enter"); wait_for_js(pg, "!document.getElementById('ctx').hidden")
            t = pg.inner_text("#ctx"); assert "None (fixed spectrum)" in t and "Panel" in t, t
            pg.locator("#ctx div", has_text="None").click(); wait_for_js(pg, "E.panels.filter(p=>p.type==='spec').every(p=>!p.link)")
            assert pg.evaluate("E.panels.filter(p=>p.type==='spec').every(p=>!p.link)") and pg.locator(f'{S} .ctl .fol').count() == 0 and "fixed" in pg.locator(f'{S} .ppair.fol:has(svg.plu)').first.get_attribute("aria-label")
            pg.locator(f'{S} .fol').first.click(); pg.locator("#ctx div", has_text="Panel").first.click(); wait_for_js(pg, "E.panels.some(p=>p.type==='spec'&&p.link)")
            assert pg.evaluate("E.panels.some(p=>p.type==='spec'&&p.link)")
        step("spectrum pair tag is the follow button: follows panel N, menu picks the chromatogram or «none» (fixed)", follow)
        def spcorr():
            S = ".pnl.spec"; pg.locator(f'{S} [data-o=corr]').first.click(); wait_for_js(pg, "!document.querySelector('.pnl.spec .corrm').hidden")
            n = (pg.locator(f'{S} .corrm').first.locator('.corri').count(), pg.locator(f'{S} .corrm').first.locator('select').count())
            assert n == (3, 1), n
            pg.locator(f'{S} .corrm').first.locator('.corri', has_text="Background of a stretch").click(); wait_for_js(pg, "E.panels.filter(p=>p.type==='spec').some(p=>p.bg==='w')")
            assert pg.evaluate("E.panels.filter(p=>p.type==='spec').some(p=>p.bg==='w')") and pg.locator(f'{S} [data-o=bw0]').count() == 1
            pg.locator(f'{S} [data-o=corr]').first.click(); pg.locator(f'{S} .corrm').first.locator('.corri', has_text="None").click(); wait_for_js(pg, "E.panels.filter(p=>p.type==='spec').every(p=>p.bg===''||p.bg==='x'||p.bg==null)")
            assert pg.evaluate("E.panels.filter(p=>p.type==='spec').every(p=>p.bg===''||p.bg==='x'||p.bg==null)")
        step("spectrum Correction: same menu as the chromatogram, without the baseline", spcorr)
        def single():
            pg.evaluate("document.querySelector('.pnl.xic [data-o=corr]').click()")
            pg.evaluate("(()=>{const p=E.panels.find(p=>p.type==='xic');const keep=E.files;E.files=[keep[0]];window.__k=keep;ctl(p)})()"); frames(pg, 2)
            try:
                assert pg.locator('.pnl.xic .corri', has_text="Subtract file").count() == 0, "one file: the Subtract file entry is not shown"
            finally:
                pg.evaluate("(()=>{E.files=window.__k;ctl(E.panels.find(p=>p.type==='xic'))})()")
        step("with one file the Subtract entry is hidden", single)
        def notice():
            # the notice of a click between two scans of an MS2 file takes room of the header: it was written over the buttons at its right
            for w in (1440, 1280, 1000, 820):
                pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 6)
                got = pg.evaluate("""() => { const p = E.panels.find(p => p.type === 'chrom'), R = e => e.getBoundingClientRect();
                    stepMsg(p, I18N.t("ms2.nearestScan", { rt: "123.45" }), true, true);
                    const n = R(p.rd), hd = R(p.el.querySelector('.hd')), hit = [...p.el.querySelectorAll('.hd :is(button, select, input)')].map(e => [e, R(e)])
                        .filter(([, b]) => b.width && b.left < n.right - 1 && b.right > n.left + 1 && b.top < n.bottom - 1 && b.bottom > n.top + 1).map(([e]) => e.title || e.dataset.a);
                    const out = { w: n.width, inside: n.right <= hd.right + 1 && n.left >= hd.left - 1, hit, text: p.rd.textContent }; stepMsg(p, "", true, false); return out; }""")
                assert not got["hit"] and got["inside"] and got["w"] > 40 and got["text"] == "Nearest scan: RT 123.45 min", (w, got)
            pg.set_viewport_size({"width": 1400, "height": 900})
        step("the nearest-scan notice covers no button of the header", notice)
        def said():
            text = "document.getElementById(E.panels.find(p => p.type === 'xic').cv.getAttribute('aria-describedby')).textContent"
            wait_for_js(pg, text + ".includes('Chromatogram: 1 trace;')")
            assert "0 integrated peaks" in pg.evaluate(text), pg.evaluate(text)
            pg.evaluate("(p => { p.traces.push({ id: E.seq++, mz: 382.4, w: 0.5, label: 'm/z 382' }); draw(p); })(E.panels.find(p => p.type === 'xic'))")
            wait_for_js(pg, text + ".includes('Chromatogram: 2 traces;')")
        step("the description of a chart counts one trace as «1 trace»", said)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
