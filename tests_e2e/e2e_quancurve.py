"""Calibration view of the card «Integrations»: with three standards and one sample of the sample table integrated on the same window, the line
button opens a dialog with the line of the engine (POST api/curve, the bytes of `flow run` with quant.curve@1) and the amount of the sample; a choice
(model) asks the engine again; a sample's name opens its chromatogram; with fewer than two standards the button is grey and says why.
Needs the site and the .wasm (python tools/prepara_sito.py)."""
# covers: mzlab/web/quancurve, mzlab/web/integrazioni-manuali, mzlab/web/lr-map, mzlab/web/rust-worker
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        print("  ", (name, "FAIL " + str(e).split("\n")[0][:300]), flush=True)
        raise
site = ROOT / "site"
if not (site / "index.html").exists() or not (site / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ or site/static/wasm not built: run python tools/prepara_sito.py")); sys.exit(1)
modules = site / "static" / "wasm-feat" / "manifest.json"
routes = json.loads(modules.read_text(encoding="utf-8")) if modules.is_file() else {}
for route in ("rotte", "flowcal"):
    if route not in routes or not all((modules.parent / routes[route][k]).is_file() for k in ("js", "wasm")):
        print("  ", ("site", f"FAIL missing {route} module: run python tools/prepara_sito.py")); sys.exit(1)
D = HERE / "shots" / "quancurve_tmp"; D.mkdir(parents=True, exist_ok=True)      # synthetic full scans (no laboratory data in this repository)
NAMES = ["-cal_a.mzML", "cal_b.mzML", "cal_c.mzML", "unknown_1.mzML"]
for i, n in enumerate(NAMES):
    ds.full_scan(D / n, 40 * i, np.random.default_rng(60 + i))
SHOT = os.environ.get("MZLAB_SHOT_DIR", "")
r = Run(port=8876, wd="/tmp/wd_quancurve")
XP = "E.panels.find(p=>p.type==='xic')"
try:
    with sync_playwright() as p:
        pg = r.page(p); errs = r.errs
        pg.set_viewport_size({"width": 1280, "height": 900})
        pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [str(D / n) for n in NAMES])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 4", timeout=120000)
        pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
        pg.wait_for_function("E.files.length >= 4 && E.pending.length === 0", timeout=120000)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})")
        def windows():
            x = None
            for i in range(4):
                pg.evaluate(f"activeFile(E.files[{i}].k)")
                pg.wait_for_function(f"{XP} && {XP}._a && {XP}._a.sr && {XP}._a.sr.length === 1 && {XP}._a.sr[0].k === E.files[{i}].k", timeout=60000)
                if x is None:
                    x = pg.evaluate(f"(()=>{{const s={XP}._a.sr[0];let k=0;s.y.forEach((v,i)=>{{if(v>s.y[k])k=i}});return s.x[k]}})()")
                pg.evaluate(f"(()=>{{const p={XP};setActive(p);p.imode=null;intTargets(p,{x},null).forEach(s=>autoInt(p,s,{x}))}})()")
                pg.wait_for_function(f"{XP}.ints.length === {i + 1}", timeout=60000)
            pg.evaluate("E.files.forEach(f => { f.vis = true; }); renderFileList(); redrawAll()")
            pg.wait_for_function("window.MANTR && MANTR.csv().split('\\n').filter(l => l && !l.includes(',sum,')).length === 5", timeout=60000)
        step("the window has a row in the four files", windows)
        def grey():
            b = pg.locator("#manint [data-qcal]")
            b.wait_for(timeout=30000)
            assert b.is_disabled()
            t = b.get_attribute("title") or b.get_attribute("data-tip")      # the page's tooltips move `title` to `data-tip`
            assert t and "Standard" in t, t
        step("without standards the button is grey and its tooltip says why", grey)
        def roles():
            # three standards with their amounts in the sample table, the fourth file a sample
            pg.evaluate("[3, 2, 1].forEach((c, i) => Object.assign(E.files[i], { role: 'std', conc: c, cunit: 'ng/mL' })); renderFileList()")
            pg.wait_for_function("document.querySelector('#manint [data-qcal]') && !document.querySelector('#manint [data-qcal]').disabled", timeout=30000)
        step("with three standards the button is on", roles)
        want = {}
        def dialog():
            pg.locator("#manint [data-qcal]").click()
            pg.wait_for_selector("#qcal-dlg[open]", timeout=120000)
            assert pg.locator("#qcal-dlg .qcal-one .qcal-svg").first.is_visible(), pg.locator("#qcal-dlg").inner_text()
            assert pg.locator("#qcal-dlg .qcal-pt").count() == 3
            row = pg.locator("#qcal-dlg .qcal-tab tbody tr", has_text="unknown_1").first.locator("td").all_inner_texts()
            want.update(pg.evaluate("""(async () => { const r = await fetch('api/curve', {method: 'POST', body: JSON.stringify({params: {model: 'linear', weight: '1/x', zero: false, signal: 'area'},
                responses: MANTR.csv(), standards: JSON.stringify(SAMPLES_DOC.doc(E.files))})}); const j = JSON.parse(await r.text());
                const rows = j.concentrations.trim().split('\\n').map(l => l.split(',')), h = rows[0];
                const u = rows.find(x => x[h.indexOf('sample')] === 'unknown_1'), c = JSON.parse(j.calibration).curves[0]; return { conc: +u[h.indexOf('concentration')], r2: c.r2, s_w: c.s_w, lo: c.range[0] }; })()"""))
            # the engine's CSV guards a name that starts like a formula with a `'`: the page shows the name of the file
            names = pg.locator("#qcal-dlg .qcal-tab .qcal-go").all_inner_texts()
            assert "-cal_a" in names and "'-cal_a" not in names, names
            roles = pg.evaluate("MANINT.rows(MANTR.csv()).slice(1).map(r => r.join())")
            assert any("-cal_a" in r for r in roles) and not any("'-cal_a" in r for r in roles), roles
            assert "Not checked" in row, row
            got = float(row[4])
            assert abs(got - want["conc"]) <= abs(want["conc"]) * 1e-3 + 1e-9, (row, want)
            assert "R²" in pg.locator("#qcal-dlg .qcal-cap").first.inner_text()
            if SHOT:
                pg.screenshot(path=os.path.join(SHOT, "quancurve.png"), full_page=False)
        step("the dialog shows the line and the sample's amount of the engine", dialog)
        def excel():
            sheets = pg.evaluate("""() => { const save = window.dlx; let out; window.dlx = (_name, sheets) => { out = sheets; };
                try { document.querySelector('#qcal-dlg [data-qcal-xlsx]').click(); } finally { window.dlx = save; } return out; }""")
            results, curves = sheets[0], sheets[1]
            assert "-cal_a" in [row[results["head"].index("sample")] for row in results["rows"]], results["rows"]
            for key in ("ion_ratio_eu", "ion_ratio_40"):
                assert all(r[results["head"].index(key)] == "not checked" for r in results["rows"])
            line = dict(zip(curves["head"], curves["rows"][0]))
            assert len(curves["head"]) == len(curves["rows"][0]) and (line["model"], line["weight"], line["through_zero"]) == ("linear", "1/x", "false"), line
            # ICH, weight 1/x: 3.3 and 10 times the scatter at the lowest standard, s_w·√lo, over the slope
            for k, f in (("lod_ich", 3.3), ("loq_ich", 10.0)):
                assert abs(line[k] - f * want["s_w"] * want["lo"] ** 0.5 / abs(line["b"])) <= 1e-9 * line[k], (k, line, want)
        step("the Excel file has the names of the files and the limits of the line", excel)
        def dilution():
            pg.keyboard.press("Escape")
            pg.wait_for_function("!document.querySelector('#qcal-dlg[open]')")
            # the «Dilution factor» column of the sample table (columns-samples.js) keeps its values here, under the name of the file
            pg.evaluate("(NB.sampleEx = NB.sampleEx || {})['unknown_1.mzML'] = { dil: 4 }")
            pg.locator("#manint [data-qcal]").click()
            pg.wait_for_selector("#qcal-dlg[open] .qcal-tab", timeout=120000)
            cell = pg.locator("#qcal-dlg .qcal-tab tbody tr", has_text="unknown_1").first.locator("td").nth(4).inner_text()
            assert "×4" in cell, cell
            assert abs(float(cell.split()[0]) - 4 * want["conc"]) <= 4 * abs(want["conc"]) * 1e-3 + 1e-9, (cell, want)
            others = pg.locator("#qcal-dlg .qcal-tab tbody tr", has_text="cal_b").first.locator("td").nth(4).inner_text()
            assert "×" not in others, others
        step("the dilution factor of the sample table multiplies the amount and is shown", dilution)
        def matrix():
            """One standard marked as made in a matrix in the «Matrix» column: the matrix table appears; one level is too few for a number."""
            d = pg.locator("#qcal-dlg")
            assert d.locator("[data-qcal-matrix]").count() == 0
            pg.keyboard.press("Escape")
            pg.evaluate("(NB.sampleEx = NB.sampleEx || {})['cal_b.mzML'] = { matrix: 'plasma' }")
            pg.locator("#manint [data-qcal]").click()
            pg.wait_for_selector("#qcal-dlg[open] [data-qcal-matrix]", timeout=120000)
            assert d.locator("[data-qcal-matrix] tbody th, [data-qcal-matrix] tbody td").all_inner_texts() == ["plasma", "–", "–"]
            assert "in a matrix" in d.locator(".qcal-tab tbody tr", has_text="cal_b").inner_text()
            if SHOT:
                for w, h in ((1280, 900), (768, 1024)):
                    pg.set_viewport_size({"width": w, "height": h})
                    pg.screenshot(path=os.path.join(SHOT, f"quancurve-matrix-{w}.png"), full_page=False)
                pg.set_viewport_size({"width": 1280, "height": 900})
            pg.evaluate("delete NB.sampleEx['cal_b.mzML']")
            pg.keyboard.press("Escape"); pg.locator("#manint [data-qcal]").click()
            pg.wait_for_function("document.querySelector('#qcal-dlg[open] .qcal-tab') && !document.querySelector('#qcal-dlg [data-qcal-matrix]')", timeout=60000)
        step("a standard made in a matrix gives the matrix effect table", matrix)
        def batches():
            """Two batches in the sample table: the menu appears, each batch gets its own section, the checks of the engine are shown."""
            d = pg.locator("#qcal-dlg")
            assert d.locator("[data-k=batches]").count() == 0
            # accuracy 111.1, 77.8 and 111.1 % in the table: the middle one is outside 15 %
            assert "Standards 2/3 within limits" in d.locator("[data-qcal-checks]").inner_text(), d.inner_text()
            # three standards: too few levels to judge the highest one; one transition: no ion ratio
            assert "Highest standard" not in d.inner_text() and "Ion ratio 0" not in d.inner_text()
            pg.keyboard.press("Escape")
            pg.evaluate("""() => { const x = NB.sampleEx = NB.sampleEx || {};
                E.files.forEach((f, i) => { const k = fileBase(f.file); x[k] = { ...(x[k] || {}), batch: i === 3 ? 'second' : 'first' }; }); }""")
            pg.locator("#manint [data-qcal]").click()
            pg.wait_for_selector("#qcal-dlg[open] [data-k=batches]", timeout=120000)
            assert d.locator(".qcal-one").count() == 1
            pg.select_option("#qcal-dlg [data-k=batches]", "separate")
            pg.wait_for_function("document.querySelectorAll('#qcal-dlg .qcal-one').length === 2", timeout=60000)
            heads = d.locator(".qcal-one h4").all_inner_texts()
            assert heads[0].endswith("(first)") and heads[1].endswith("(second)"), heads
            assert [d.locator(".qcal-one").nth(i).locator("tbody tr").count() for i in (0, 1)] == [3, 1]
            # the batch without standards has no amount, and says why
            assert "no line" in d.locator(".qcal-one").nth(1).locator("tbody tr").inner_text()
            assert pg.evaluate("NB.qcal.batches") == "separate"
            if SHOT:
                pg.screenshot(path=os.path.join(SHOT, "quancurve-batches.png"), full_page=False)
            pg.evaluate("Object.values(NB.sampleEx).forEach(x => delete x.batch)")
            pg.keyboard.press("Escape"); pg.locator("#manint [data-qcal]").click()
            pg.wait_for_function("document.querySelector('#qcal-dlg[open]') && document.querySelectorAll('#qcal-dlg .qcal-one').length === 1 && !document.querySelector('#qcal-dlg [data-k=batches]')", timeout=60000)
        step("a line for each batch, with the checks of the engine", batches)
        def signs():
            """A saturated highest standard and an ion ratio out of the band, on a table with invented areas for the files open here."""
            pg.keyboard.press("Escape")
            pg.evaluate("""async () => {
                const roles = E.files.map(f => ({ role: f.role, conc: f.conc })), src = NB.qcal;
                [1, 2, 4, 20].forEach((c, i) => Object.assign(E.files[i], { role: 'std', conc: c, cunit: 'ng/mL' }));
                const name = i => E.files[i].file.replace(/\\.mzML$/i, ''), ratio = [0.5, 0.5, 0.5, 1];
                const rows = [100, 200, 400, 1000].flatMap((a, i) => [`"${name(i)}",300>100,${a},,,,,`,
                    `"${name(i)}",300>200,${a * ratio[i]},${ratio[i]},0.5,0.25,${i < 3 ? 'pass,pass' : 'fail,fail'}`]);
                await QUANCURVE.open(['sample,channel,area,ion_ratio,ion_ratio_ref,ion_ratio_tol,ion_ratio_eu,ion_ratio_40\\n' + rows.join('\\n') + '\\n']);
                window.__before = { roles, src };
            }""")
            d = pg.locator("#qcal-dlg[open]"); d.wait_for(timeout=60000)
            line = d.locator("[data-qcal-checks]").first.inner_text()
            assert "Highest standard reads 50%" in line and "Ion ratio 3/4 pass" in line, line
            said = d.locator(".qcal-warn").inner_text()
            assert "saturated" in said and "ion ratio more than 40%" in said and "blank" not in said, said
            assert d.evaluate("e => e.scrollWidth <= e.clientWidth + 1")
            if SHOT:
                for w, h in ((1280, 900), (1440, 900), (1024, 768), (768, 1024)):
                    pg.set_viewport_size({"width": w, "height": h})
                    pg.screenshot(path=os.path.join(SHOT, f"quancurve-signs-{w}.png"), full_page=False)
                pg.set_viewport_size({"width": 1280, "height": 900})
            pg.keyboard.press("Escape")
            pg.evaluate("""() => { __before.roles.forEach((v, i) => Object.assign(E.files[i], v)); NB.qcal = __before.src; renderFileList(); }""")
            pg.locator("#manint [data-qcal]").click()
            pg.wait_for_function("document.querySelector('#qcal-dlg[open]') && document.querySelectorAll('#qcal-dlg .qcal-pt').length === 3", timeout=60000)
        step("a saturated standard and an ion ratio out of the band are said", signs)
        def recovery():
            """A spiked sample chosen in the dialog: two standards, the matrix at 1 ng/mL, 2 added and 2.9 found, so 95 %."""
            pg.keyboard.press("Escape")
            pg.evaluate("""async () => {
                window.__kept = { roles: E.files.map(f => ({ role: f.role, conc: f.conc })), nb: structuredClone(NB.qcal), ex: structuredClone(NB.sampleEx) };
                NB.sampleEx = {};
                E.files.forEach((f, i) => Object.assign(f, i < 2 ? { role: 'std', conc: i + 1, cunit: 'ng/mL' } : { role: 'sample', conc: undefined }));
                const names = E.files.map(f => f.file.replace(/\\.mzML$/i, ''));
                window.__names = names;
                await QUANCURVE.open(['sample,channel,area\\n' + [100, 200, 290, 100].map((a, i) => `"${names[i]}",m,${a}`).join('\\n') + '\\n']);
            }""")
            d = pg.locator("#qcal-dlg[open]"); d.wait_for(timeout=60000)
            names = pg.evaluate("__names")
            d.locator(".qcal-spikes summary").click()
            assert d.locator("[data-spike=s] option").count() == 3, "a standard cannot be a spiked sample"
            d.locator("[data-spike=s]").select_option(names[2]); d.locator("[data-spike=x]").fill("2"); d.locator("[data-spike=u]").select_option(names[3])
            d.locator("[data-spike-form] button").click()
            pg.wait_for_function("document.querySelector('#qcal-dlg [data-qcal-checks]')?.textContent.includes('Recovery')", timeout=60000)
            line = d.locator("[data-qcal-checks]").inner_text()
            assert "Recovery at 2 ng/mL (1/1): 95%" in line, line
            assert d.locator(".qcal-tab tbody tr", has_text=names[2]).locator("td").nth(1).inner_text() == "Spike"
            assert pg.evaluate("NB.qcal.spikes.length") == 1
            if SHOT:
                for w, h in ((1280, 900), (768, 1024)):
                    pg.set_viewport_size({"width": w, "height": h})
                    pg.screenshot(path=os.path.join(SHOT, f"quancurve-recovery-{w}.png"), full_page=False)
                pg.set_viewport_size({"width": 1280, "height": 900})
            d.locator("[data-spike-del]").click()
            pg.wait_for_function("!document.querySelector('#qcal-dlg [data-qcal-checks]')?.textContent.includes('Recovery')", timeout=60000)
            pg.keyboard.press("Escape")
            pg.evaluate("""() => { __kept.roles.forEach((v, i) => Object.assign(E.files[i], v)); NB.qcal = __kept.nb; NB.sampleEx = __kept.ex; renderFileList(); }""")
            pg.locator("#manint [data-qcal]").click()
            pg.wait_for_function("document.querySelector('#qcal-dlg[open]') && document.querySelectorAll('#qcal-dlg .qcal-pt').length === 3", timeout=60000)
        step("a spiked sample chosen in the dialog gives its recovery", recovery)
        def typed_form():
            """The engine's answer arrives while the added amount is being typed: the redraw waits, and what is typed and not added yet stays."""
            pg.keyboard.press("Escape")
            pg.evaluate("""async () => {
                window.__kept = { roles: E.files.map(f => ({ role: f.role, conc: f.conc })), nb: structuredClone(NB.qcal), ex: structuredClone(NB.sampleEx) };
                NB.sampleEx = {};
                E.files.forEach((f, i) => Object.assign(f, i < 2 ? { role: 'std', conc: i + 1, cunit: 'ng/mL' } : { role: 'sample', conc: undefined }));
                window.__names = E.files.map(f => f.file.replace(/\\.mzML$/i, ''));
                await QUANCURVE.open(['sample,channel,area\\n' + [100, 200, 290, 100].map((a, i) => `"${__names[i]}",m,${a}`).join('\\n') + '\\n']);
                const hold = CAMPI.hold; window.__held = 0; CAMPI.hold = (...a) => { const r = hold(...a); if (r) __held++; return r; };
            }""")
            d = pg.locator("#qcal-dlg[open]"); d.wait_for(timeout=60000)
            names = pg.evaluate("__names")
            d.locator(".qcal-spikes summary").click()
            d.locator("[data-spike=s]").select_option(names[2])
            d.locator("[data-spike=x]").click(); pg.keyboard.type("2")
            drawn = "!document.querySelector('#qcal-dlg [data-stale]')"
            # another choice asks the engine again; the focus stays in the amount
            pg.evaluate("""() => { document.querySelector('#qcal-dlg h3').dataset.stale = '1';
                const w = document.querySelector('#qcal-dlg [data-k=weight]'); w.selectedIndex = (w.selectedIndex + 1) % w.options.length; w.dispatchEvent(new Event('change')); }""")
            pg.wait_for_function(f"window.__held > 0 || {drawn}", timeout=60000)
            x = d.locator("[data-spike=x]")
            assert x.input_value() == "2", repr(x.input_value())
            pg.keyboard.type("5")
            pg.keyboard.press("Tab")
            pg.wait_for_function(drawn, timeout=60000)
            assert x.input_value() == "25", repr(x.input_value())
            assert d.locator("[data-spike=s]").input_value() == names[2] and x.is_visible()
            assert pg.evaluate("document.activeElement?.dataset.spike") == "u"
            d.locator("[data-spike=u]").select_option(names[3])
            d.locator("[data-spike-form] button").click()
            pg.wait_for_function("NB.qcal.spikes.length === 1 && document.querySelector('#qcal-dlg [data-qcal-checks]')?.textContent.includes('Recovery')", timeout=60000)
            assert x.input_value() == "", "an added sample leaves an empty form"
            pg.keyboard.press("Escape")
            pg.evaluate("""() => { __kept.roles.forEach((v, i) => Object.assign(E.files[i], v)); NB.qcal = __kept.nb; NB.sampleEx = __kept.ex; renderFileList(); }""")
            pg.locator("#manint [data-qcal]").click()
            pg.wait_for_function("document.querySelector('#qcal-dlg[open]') && document.querySelectorAll('#qcal-dlg .qcal-pt').length === 3", timeout=60000)
        step("a value typed for a spiked sample survives the redraw", typed_form)
        def model():
            pg.focus("#qcal-dlg [data-k=model]")
            pg.select_option("#qcal-dlg [data-k=model]", "quadratic")
            pg.wait_for_function("document.querySelector('#qcal-dlg .qcal-cap') && document.querySelector('#qcal-dlg .qcal-cap').textContent.includes('x²')", timeout=60000)
            assert pg.evaluate("document.activeElement?.dataset.k === 'model'")
            assert pg.evaluate("""() => [...document.querySelectorAll('#qcal-dlg .qcal-pt')].every(p => {
                const b = p.getBoundingClientRect(); return b.width >= 24 && b.height >= 24;
            })""")
        step("a quadratic model retains focus and the points have accessible targets", model)
        def kept():
            def shown():
                pg.locator("#manint [data-qcal]").click(timeout=60000)
                pg.wait_for_selector("#qcal-dlg[open] .qcal-tab", timeout=120000)
                return pg.evaluate("""() => { const d = document.querySelector('#qcal-dlg'), v = k => d.querySelector(`[data-k=${k}]`);
                    return [v('model').value, v('weight').value, v('signal').value, d.querySelector('[data-use="cal_b"]').checked, v('istd').selectedOptions[0].textContent]; }""")
            def ask(sel, value):
                pg.evaluate("window.__body = document.querySelector('.qcal-body')")
                pg.select_option(sel, value); pg.wait_for_function("document.querySelector('.qcal-body') !== window.__body", timeout=60000)
            ask("#qcal-dlg [data-k=model]", "linear"); ask("#qcal-dlg [data-k=weight]", "1"); ask("#qcal-dlg [data-k=signal]", "height")
            pg.fill("#qcal-dlg [data-k=why]", "bad vial"); pg.evaluate("window.__body = document.querySelector('.qcal-body')")
            pg.locator("#qcal-dlg [data-use='cal_b']").click(); pg.wait_for_function("document.querySelector('.qcal-body') !== window.__body", timeout=60000)
            # the reason in the user's words, on the hollow point and on the note of the row
            assert "bad vial" in pg.locator("#qcal-dlg .qcal-pt[data-go=cal_b] title").text_content()
            assert pg.locator("#qcal-dlg .qcal-tab tr", has_text="cal_b").locator("td").last.evaluate("e => e.title || e.dataset.tip") == "bad vial"
            pg.keyboard.press("Escape"); before = pg.evaluate("MANTR.csv()")
            pg.evaluate(f"(() => {{ const p = {XP}; pushIh(p); p.ints[3].b += 0.1; draw(p); uiSave(); }})()")
            pg.wait_for_function("old => MANTR.csv() && MANTR.csv() !== old", arg=before, timeout=60000)
            want = ["linear", "1", "height", False, "None"]
            now = shown(); assert now == want, ("a corrected peak keeps the choices", now)
            pg.keyboard.press("Escape")
            # an internal standard with no peak now: named as not used, never replaced by "None" in silence
            pg.evaluate("NB.qcal = { ...NB.qcal, istd: 'gone' }; uiSave(true); nbSave(true)"); pg.evaluate("nbFlight"); pg.reload()
            pg.wait_for_function("window.MANTR && MANTR.csv() && document.querySelector('#manint [data-qcal]:not([disabled])')", timeout=120000)
            now = shown(); assert now[:4] == want[:4] and now[4].startswith("gone (not in the table"), ("a reload keeps the choices", now)
            ask("#qcal-dlg [data-k=istd]", ""); assert pg.evaluate("NB.qcal.istd") == ""
        step("model, weight, signal and exclusions outlive a corrected peak and a reload", kept)
        def go():
            pg.locator("#qcal-dlg .qcal-go", has_text="unknown_1").first.click()
            pg.wait_for_function("!document.querySelector('#qcal-dlg[open]') && E.files[E.cur] && E.files[E.cur].file === 'unknown_1.mzML'", timeout=30000)
        step("a sample's name opens its chromatogram", go)
        def point():
            pg.locator("#manint [data-qcal]").click()
            dot = pg.locator("#qcal-dlg[open] .qcal-pt").first
            sample = dot.get_attribute("data-go")
            dot.press("Enter")
            pg.wait_for_function("s => !document.querySelector('#qcal-dlg[open]') && E.files[E.cur].file === s + '.mzML'", arg=sample)
        step("Enter on a calibration point opens its sample", point)
        def several():
            """A second peak of the channel in one file: no amount there, with the note, and the line of the other files stays."""
            before = pg.evaluate("MANTR.csv()")
            pg.evaluate(f"(() => {{ const p = {XP}, i = p.ints[3], w = i.b - i.a; pushIh(p); p.ints.push({{ ...i, id: E.seq++, a: i.b + w, b: i.b + 2 * w }}); draw(p); }})()")
            pg.wait_for_function("old => MANTR.csv() && MANTR.csv() !== old", arg=before, timeout=60000)
            pg.locator("#manint [data-qcal]").click(timeout=60000)
            pg.wait_for_selector("#qcal-dlg[open] .qcal-tab", timeout=120000)
            row = pg.locator("#qcal-dlg .qcal-tab tr", has_text="unknown_1").locator("td").all_inner_texts()
            assert row[-1] == "more than one peak" and row[4].startswith("–"), row
            assert "R²" in pg.locator("#qcal-dlg .qcal-cap").inner_text() and "more than one peak" in pg.locator("#qcal-dlg .qcal-warn").inner_text()
        step("two peaks of one channel in a file leave only that file without an amount", several)
        def digits():
            """A limit of 0.0014 keeps three digits and a negative term has one sign."""
            got = pg.evaluate(r"""async () => {
                const original = window.fetch, c = { analyte: 'A', a: 2, b: -3, c: 0, n: 3, r2: 1, range: [0.00123, 4], lod: [{ method: 'sn_3', value: 0.0014118 }], loq: [], points: [] };
                try {
                    window.fetch = async (url, ...args) => url === 'api/curve' ? new Response(JSON.stringify({ calibration: JSON.stringify({ curves: [c] }), concentrations: 'sample,analyte,role\ns,A,sample' })) : original(url, ...args);
                    document.querySelector('#qcal-dlg').close();
                    await QUANCURVE.open(['sample,label,start_min,end_min\ns,A,1,2']);
                    return document.querySelector('#qcal-dlg .qcal-cap').textContent;
                } finally { window.fetch = original; }
            }""")
            assert "0.00141" in got and "0.00123–4" in got and "2 − 3·x" in got, got
        step("small limits keep their digits", digits)
        def whole():
            """A percentage with no decimals keeps its zeros: 100 % and 110 % do not read 1 % and 11 %."""
            got = pg.evaluate(r"""async () => {
                const original = window.fetch, checks = { standards: { n: 0 }, qc: [], blanks: [], recovery: [], ion_ratio: null,
                    istd: { cv_pct: 5, lowest: { pct: 100 }, highest: { pct: 110 } } };
                const c = { analyte: 'A', a: 0, b: 100, c: 0, n: 3, r2: 1, range: [1, 4], lod: [], loq: [], points: [], checks };
                try {
                    window.fetch = async (url, ...args) => url === 'api/curve' ? new Response(JSON.stringify({ calibration: JSON.stringify({ curves: [c] }), concentrations: 'sample,analyte,role\ns,A,sample' })) : original(url, ...args);
                    document.querySelector('#qcal-dlg').close();
                    await QUANCURVE.open(['sample,label,start_min,end_min\ns,A,1,2']);
                    const s = document.querySelector('#qcal-dlg [data-qcal-checks] span');
                    return [s.getAttribute('title') || s.getAttribute('data-tip'), document.querySelector('#qcal-dlg .qcal-cap').textContent];
                } finally { window.fetch = original; }
            }""")
            assert "100% to 110% of the median" in got[0], got
            assert "y = 0 + 100·x" in got[1], got
        step("whole numbers keep their zeros", whole)
        def vertex():
            pg.evaluate(r"""async () => {
                const original = window.fetch;
                const c = { analyte: 'A', a: .1, b: 1.2, c: -.3, points: [[1,1],[3,1],[4,.1]].map(([x,y]) => ({x,y,sample:'s',used:true})) };
                try {
                    window.fetch = async (url,...args) => url === 'api/curve' ? new Response(JSON.stringify({
                        calibration: JSON.stringify({curves:[c]}), concentrations:'sample,analyte,role\n'+'s,A,standard'
                    })) : original(url,...args);
                    await QUANCURVE.open(['sample,label,start_min,end_min\ns,A,1,2\ns,B,1,2\nsum,A|B,0,2\nsum,total,,']);
                    const mock = window.fetch;
                    let selected;
                    window.fetch = (url, opts) => {
                        if (url === 'api/curve') selected = JSON.parse(opts.body).params.istd;
                        return mock(url, opts);
                    };
                    const standard = document.querySelector('#qcal-dlg [data-k=istd]');
                    if ([...standard.options].some(o => o.value === 'total')) throw new Error('Aggregate in standards');
                    standard.value = 'A|B';
                    standard.dispatchEvent(new Event('change'));
                    for (let frame = 0; standard.isConnected && frame < 60; frame++) {
                        await new Promise(resolve => requestAnimationFrame(resolve));
                    }
                    if (standard.isConnected) throw new Error('Calibration did not refresh');
                    if (selected?.literal !== 'A|B') throw new Error('Expected a literal internal standard');
                    const box = document.querySelector('#qcal-dlg [data-use]');
                    document.querySelector('#qcal-dlg [data-k=why]').value = 'synthetic';
                    document.querySelector('#qcal-dlg [data-k=why]').dispatchEvent(new Event('change'));
                    box.focus(); box.click();
                    if (!box.closest('.qcal-body').inert) throw new Error('Pending results are still interactive');
                    box.click();
                    for (let frame = 0; box.isConnected && frame < 60; frame++) {
                        await new Promise(resolve => requestAnimationFrame(resolve));
                    }
                    if (box.isConnected) throw new Error('Calibration did not refresh');
                } finally { window.fetch = original; }
            }""")
            assert pg.evaluate("document.activeElement?.dataset.use === 's' && !document.activeElement.checked")
            assert pg.evaluate("document.querySelector('#qcal-dlg .qcal-fit').getBBox().y >= 0")
        step("a quadratic peak stays inside the plot and exclusions keep focus", vertex)
        def own_standard():
            """Isotope dilution: two analytes, each over its own labelled standard, recomputed by hand; the choice survives a reopening of the dialog."""
            rows = ["sample,label,area,height,snr,start_min,end_min,origin"]
            for name, x in (("-cal_a", 3), ("cal_b", 2), ("cal_c", 1), ("unknown_1", 1.5)):
                rows += [f"{name},{a},{y},1,50,1,2,manual" for a, y in (("A", 100 * x), ("IS-A", 50), ("B", 90 * x), ("IS-B", 30 * x if name == "unknown_1" else 30))]
            pg.evaluate("csv => { window.__own = csv; document.querySelector('#qcal-dlg').close(); NB.qcal = null; return QUANCURVE.open([csv]); }", "\n".join(rows))
            pg.wait_for_selector("#qcal-dlg[open] [data-is]", timeout=60000)
            def ask(sel, value):
                pg.evaluate("window.__body = document.querySelector('.qcal-body')")
                pg.select_option(sel, value); pg.wait_for_function("document.querySelector('.qcal-body') !== window.__body", timeout=60000)
            for k, v in (("model", "linear"), ("signal", "area"), ("weight", "1"), ("istd", "IS-A")): ask(f"#qcal-dlg [data-k={k}]", v)
            pg.focus("#qcal-dlg [data-is=B]"); ask("#qcal-dlg [data-is=B]", "IS-B")
            assert pg.evaluate("document.activeElement.dataset.is") == "B", "the focus stays on the choice"
            # a standard left out whose file is closed now: its choice waits, the lines are still computed
            pg.evaluate("S => { document.querySelector('#qcal-dlg').close(); NB.qcal.exclude = [{ a: 'A', s: 'closed', why: 'bad vial' }]; return QUANCURVE.open([window.__own]); }")
            pg.wait_for_selector("#qcal-dlg[open] [data-is=B]", timeout=60000)
            def amounts():
                return pg.evaluate("""() => Object.fromEntries([...document.querySelectorAll('#qcal-dlg .qcal-one')].map(s => [s.querySelector('h4').textContent,
                    [s.querySelector('[data-is]').value, parseFloat([...s.querySelectorAll('tbody tr')].find(r => r.textContent.includes('unknown_1')).querySelectorAll('td')[4].textContent)]]))""")
            # A: 150/50 over a slope of 2; B: 135/45 over a slope of 3; both times the dilution of 4 typed above. The standard of each is not an analyte any more
            want = {"A": ["IS-A", 6], "B": ["IS-B", 4]}
            assert amounts() == want, amounts()
            pg.evaluate("() => { document.querySelector('#qcal-dlg').close(); return QUANCURVE.open([window.__own]); }")
            pg.wait_for_selector("#qcal-dlg[open] [data-is=B]", timeout=60000)
            assert amounts() == want, amounts()
        step("each analyte can have its own internal standard", own_standard)
        bad = [e for e in errs if e[0] in ("pageerror", "console.error")]
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(bad[:3])) if bad else None)
finally:
    r.close()
for s in steps: print("  ", s)
