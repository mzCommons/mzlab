"""Search box, calculations: two masses give their difference and ppm, a window or a resolving power is calculated, a conversion names its molar mass,
a series of a repeating unit lists its members; each row copies its value. A range such as 250.8-251.5 stays a range (no pair row)."""
# covers: mzlab/web/ricerca.js, mzlab/web/lang/en/palette.js, crates/mzlab-core/src/search_box
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ricerca_calcolo.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
r = Run(port=8905, wd="/tmp/wd_ricerca_calcolo")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")])
        pg.click("#opbtn"); ready(pg)
        def opn():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
        rows = lambda: pg.inner_text("#pal-l")
        def typ(q, want):
            pg.fill("#pal-in", q); wait_for_js(pg, f"document.querySelector('#pal-l').innerText.includes({want!r})")
        def pair():
            opn(); typ("400.1 400.1023", "Δ +0.0023 Da · +5.7 ppm")
            first = pg.locator("#pal-l li[role=option]").first.inner_text()
            assert "Δ +0.0023 Da" in first and "Δ = b − a" in first, ("the Δ row comes first and shows its rule", first)
            pg.keyboard.press("Enter"); wait_for_js(pg, "document.querySelector('#toast-container') && document.querySelector('#toast-container').innerText.includes('Copied')")
        step("«400.1 400.1023»: the Δ row first, with its rule; Enter copies", pair)
        def loss():
            opn(); typ("305.1234 - 261.1336", "Δ 43.9898"); assert "CO2" in rows(), rows(); pg.keyboard.press("Escape")
        step("«305.1234 - 261.1336»: Δ 43.9898 and the loss it is compatible with", loss)
        def rng():
            opn(); pg.fill("#pal-in", "250.8-251.5");
            wait_for_js(pg, "!document.querySelector('#pal-l').innerText.includes('Δ')"); assert "Calculation" not in rows(); pg.keyboard.press("Escape")
        step("«250.8-251.5» stays a range: no pair row", rng)
        def small():
            opn(); typ("5 ppm 400", "±0.0020 Da (399.9980-400.0020)"); typ("R 400 0.01", "R 40,000"); typ("R 70000 400", "FWHM 0.0057"); pg.keyboard.press("Escape")
        step("window and resolving power", small)
        def conv():
            opn(); typ("10 ng/mL caffeine in nM", "51.5 nM"); t = rows(); assert "M = 194.19 g/mol" in t, t; pg.keyboard.press("Escape")
        step("«10 ng/mL caffeine in nM»: the value with the molar mass used", conv)
        def series():
            opn(); typ("412.9664 +CF2", "CF2 series"); t = rows(); assert "362.9696" in t and "462.9632" in t, t
            assert "XIC of the series" in t, t; pg.keyboard.press("Escape")
        step("«412.9664 +CF2»: the members and the XIC of the series", series)
        def members():
            opn(); typ("CH2 series 180.2", "m/z 194.2")
            t = rows(); assert "m/z 152.2" in t and "194.2" in t and "apex" in t, ("a row for each member the open file holds", t)
            typ("CF2 series 900", "no member of the series found"); pg.keyboard.press("Escape")
        step("«CH2 series 180.2»: a row per member the open file holds; «CF2 series 900»: one calm row", members)
        def mdf():
            opn(); typ("mdf 0.00-0.99 m/z 100-1000", "Draw the filtered chromatogram")
            pg.locator("#pal-l li[role=option]", has_text="Draw the filtered chromatogram").first.click()
            wait_for_js(pg, "E.panels.some(p => p.type === 'xic' && p.traces.some(t => t.mdf))")
            # the trace of the window that holds every defect is the whole signal of the file: the route answered and the panel got numbers
            tot = pg.evaluate("(async () => { const f = E.files[0], d = await getMdf(f.k, [0, 0.99], [100, 1000], f.lv); return d.y.reduce((a, b) => a + b, 0); })()")
            assert tot > 0, tot
        step("«mdf 0.00-0.99 m/z 100-1000»: a row draws the filtered chromatogram in an XIC panel", mdf)
        def inspec():
            c = pg.evaluate("""()=>{const p=E.panels.find(q=>q.type==='chrom'&&q._a),r=p.cv.getBoundingClientRect();return {px:r.left+r.width/2,py:r.top+r.height/2}}""")
            pg.mouse.dblclick(c["px"], c["py"]); wait_for_js(pg, "E.panels.some(p => p.type === 'spec' && p._a && p._a.data && p._a.data.length)"); wait_for_js(pg, "E.panels.filter(p => p.type === 'spec' && p._a && p._a.data && p._a.data.length).length >= 2")
            m = pg.evaluate("(()=>{const d=ricSpec()._a.data[0].d;let j=0;d.y.forEach((v,i)=>{if(v>d.y[j])j=i});return d.mz[j]})()")
            opn()
            typ(f"m/z {m + 0.0003:.4f}", "of the base peak")
            t = rows(); assert "In this spectrum" in t.replace("IN THIS SPECTRUM", "In this spectrum") and "100 % of the base peak" in t, t
            typ("m/z 12.3456", "no peak in the window")
            pg.keyboard.press("Escape")
        step("«m/z» of the open spectrum: its nearest peak, error and share of the base peak", inspec)
        def gap():
            # FullScan-0min has scans at 0.508733 and 0.523433 min, none in this interval.
            chrom = pg.evaluate("""() => {
                const c = E.panels.find(q => q.type === 'chrom' && q._a);
                for (const s of E.panels.filter(q => q.type === 'spec' && q.link === c.id)) closePanelWithUndo(s);
                c.sel = null;
                setActive(c);
                return c.id;
            }""")
            linked = f"E.panels.find(q => q.type === 'spec' && q.link === {chrom})"
            def average():
                opn(); typ("spectrum 0.510-0.512", "Spectrum averaged over"); pg.keyboard.press("Enter")
                wait_for_js(pg, f"""(s => s?.r0 === 0.51 && s.r1 === 0.512 && !s._a &&
                    s._say === I18N.t('spec.noScan'))({linked})""", 5000)
                return pg.evaluate(f"{linked}.id")
            panel = average()
            opn(); typ("spectrum 0.511", "Spectrum at 0.511 min"); pg.keyboard.press("Enter")
            wait_for_js(pg, f"""(s => s?._a?.data?.[0]?.d.scans === 1 &&
                s.r0 < 0.508734 && s.r1 > 0.508733)({linked})""", 5000)
            assert average() == panel
        step("spectrum command: average stays empty across a gap, a point snaps to the nearest scan", gap)
        def jumps():
            pg.set_input_files("#pick", [str(EX / "FullScan-5min.mzML")]); pg.click("#opbtn"); wait_for_js(pg, "E.files.filter(f => !f.gone).length >= 2")
            opn(); typ("scan 10", "Go to scan 10")
            rt = pg.evaluate("fetch('api/scanlist?k=' + E.cur + '&level=1').then(r => r.json()).then(t => t.rt[t.no.indexOf(10)])")
            pg.keyboard.press("Enter")
            wait_for_js(pg, f"E.panels.some(p => p.type === 'chrom' && Math.abs(p.cur - {rt}) < 1e-6)")
            opn(); typ("scan 999999", "Go to scan 999999"); pg.keyboard.press("Enter")
            wait_for_js(pg, "document.querySelector('#toast-container') && document.querySelector('#toast-container').innerText.includes('This file has scans')")
            k1 = pg.evaluate("E.files.filter(f => !f.gone)[1].k")
            opn(); typ("fullscan 5", "FullScan-5min")
            pg.locator("#pal-l li[role=option]", has_text="FullScan-5min").first.click()
            wait_for_js(pg, f"E.cur === {k1}"); ready(pg)
            wait_for_js(pg, "ricChrom()?._a?.sr?.length")
        step("«scan 10», a scan out of range and a piece of a file name", jumps)
        def cmdargs():
            opn(); typ("spectrum 0.5", "Spectrum at 0.5 min"); pg.keyboard.press("Enter")
            # The file starts at 0.51365 min: the cursor sits at 0.5 only until the spectrum panel snaps it to the nearest scan, and a busy
            # machine can finish that snap before the first poll. Both states are the answer of the command.
            near = pg.evaluate("fetch('api/nearest_scan?k=' + E.cur + '&rt=0.5&level=1').then(r => r.json()).then(n => n.rt)")
            wait_for_js(pg, f"""E.panels.some(p => p.type === 'chrom' && (Math.abs(p.cur - 0.5) < 1e-6 || Math.abs(p.cur - {near}) < 1e-6)) &&
                E.panels.some(p => p.type === 'spec')""")
            opn(); typ("map 200-400", "m/z 200\u2013400"); pg.keyboard.press("Enter")
            # Opening a map leaves the chromatogram active. Zoom targets the selected panel.
            target = "E.panels.find(p => p.type === 'map' && p.zoomY?.[0] === 200 && p.zoomY[1] === 400)"
            wait_for_js(pg, f"{target}?._a?.full?.length === 2")
            mid, lo, hi = pg.evaluate(f"() => {{ const m = {target}; setActive(m); return [m.id, ...m._a.full]; }}")
            start, end = round(lo + (hi - lo) / 4, 4), round(lo + (hi - lo) / 2, 4)
            assert lo < start < end < hi, (lo, start, end, hi)
            opn(); typ(f"zoom rt {start:.4f}-{end:.4f}", f"Zoom the active panel to RT {start:.4f}")
            pg.keyboard.press("Enter")
            wait_for_js(pg, f"""E.active?.id === {mid} && E.active.type === 'map' && E.active.zoom &&
                Math.abs(E.active.zoom[0] - {start}) < 1e-6 && Math.abs(E.active.zoom[1] - {end}) < 1e-6""")
        def open3d():
            opn(); typ("3d", "3D map"); pg.keyboard.press("Enter")
            wait_for_js(pg, "!!document.querySelector('dialog.m3d[open], #bigdlg[open]')")
            pg.keyboard.press("Escape")                  # a modal dialog blocks the palette of the next steps
            wait_for_js(pg, "!document.querySelector('dialog.m3d[open], #bigdlg[open]')")
        step("«3d» opens the 3D viewer of the first scan file", open3d)
        def export_rows():
            opn(); typ("export table csv", "points table of the map as CSV"); pg.keyboard.press("Enter")
            wait_for_js(pg, "document.querySelector('#toast-container') && document.querySelector('#toast-container').innerText.includes('Nothing to export')")   # no map table is open: the answer says so
            opn(); typ("export mzml", "Save the converted mzML files")
            pg.keyboard.press("Escape")
        step("«export table csv» and «export mzml» show their row and say so when there is nothing to export", export_rows)
        step("«spectrum 0.5», «map 200-400», «zoom rt» inside the selected map: the parsed row, then the panel call", cmdargs)
        step("no engine miss", lambda: (lambda m: m == [] or (_ for _ in ()).throw(AssertionError(m)))(pg.evaluate("window.MZLAB_LR_MISS || []")))
finally:
    r.close()
for s in steps: print("  ", s)
print("--- BROWSER ERRORS", len(r.errs))
for e in r.errs: print(e)
bad = [e for e in r.errs if "escape its sandboxing" not in str(e)]
sys.exit(1 if any(s[1] != "ok" for s in steps) or bad else 0)
