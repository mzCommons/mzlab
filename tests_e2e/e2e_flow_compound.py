"""The page of one compound of the Flow results (flow/lazy/flow-button-compound.js) with the two high-resolution example files and their molecule: the molecule and its products have a name, each datum stands once, the structures a product
can have stand beside its MS2, linked both ways, the area runs over real time, the copies hold what they say, and Open in Data shows the XIC.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_compound.py"""
# covers: flow/lazy/flow-batch-desktop.js, flow/lazy/flow-button-compound.js, flow/lazy/flow-button-card.js, flow/lazy/flow-button-figures.js, flow/lazy/flow-button-scan.js, mzlab/web/picchi.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-rows.js, flow/lazy/flow-button-structures.js, flow/lazy/flow-button-reasons.js, flow/lazy/worker-flow-structures.js, flow/lazy/flow-evidence.js, mzlab/web/explore.js
import os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()
SAID = ".tp-said:not(.tp-ions-status)"      # the answer on the structure, not the note on the ions of the parent
PEAKS = ".tp-peaks:not(.tp-ions *)"      # nor its table of those ions

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_compound_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)

try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce", permissions=["clipboard-read", "clipboard-write"]).new_page(); pg.set_default_timeout(120000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        # the example files have no conjugate: the network of the run gets a loss on one product, as the engine writes it
        pg.add_init_script("{ const parse = JSON.parse; JSON.parse = (...x) => { const v = parse(...x); if (v?.schema === 'rete/1') for (const n of v.nodes) if (n.tp_name === 'TP 333') n.loss = 'glucuronide'; return v; }; }")
        pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
        one, table = pg.locator("#flow-review .flow-one"), pg.locator("#flow-review .flow-table")
        copied = lambda: pg.evaluate("navigator.clipboard.read().then(async all => { const out = {}; for (const i of all) for (const t of i.types) { const b = await i.getType(t); out[t] = t.startsWith('text') ? await b.text() : b.size; } return out; })")
        def press(name):
            b = one.get_by_role("button", name=name, exact=True).first      # the word stays 1.8 s: heard when it is written, so a busy machine cannot miss it
            b.evaluate("""b => { const s = b.parentElement.querySelector('[role=status]'); window.__said = new Promise(done => {
                new MutationObserver((_, o) => { if (s.textContent) { o.disconnect(); done(s.textContent); } }).observe(s, {childList: true}); }); }""")
            b.click(); assert pg.evaluate("window.__said") == "Copied"; return copied()
        def read():
            expect(one.get_by_text("Reading the signal")).to_have_count(0, timeout=60000)

        def named():
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached")
            pg.set_input_files("#pick", [str(ROOT / "mzlab" / "web" / "esempi" / n) for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")])
            pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2"); pg.locator("#flow-start").click()
            go = pg.locator("#flow-review").get_by_role("button", name="Start", exact=True); expect(go).to_be_enabled(timeout=120000); go.click()
            expect(table.locator("tbody tr").first).to_be_visible(timeout=120000)
            first = table.locator("tbody tr[data-uid]").first.locator("td:first-child"); expect(first).to_contain_text("timolol"); expect(first).to_contain_text("Molecule")
            expect(table.get_by_role("columnheader", name="Trend, 0 to 10 min")).to_be_visible()
            assert table.get_by_role("button", name=re.compile("^TP ")).count() >= 3
        step("the table: the molecule has its name, each product its own, the trend has the times with their unit", named)

        def overview():
            scheme = pg.locator("#flow-review .tp-map")
            expect(scheme).to_contain_text("Proposed products: 5")
            expect(scheme).to_contain_text("→")
            expect(pg.locator(".flow-ion-search form")).to_be_hidden()
            link = scheme.get_by_role("button", name="Show row for TP 333", exact=True)
            link.press("Enter")
            expect(table.locator("tr.tp-current")).to_contain_text("TP 333")
            expect(table.locator("tr.tp-current button").first).to_be_focused()
            expect(scheme).to_contain_text("→ TP 333")
        step("the scheme follows row identifiers and moves keyboard focus to the selected product", overview)

        def preview():
            # Use the actual renderer: the parent is drawn, with marks only where the engine places them (the marks are tested in e2e_flow_previews), and the enlarged copy is the same drawing.
            pg.set_viewport_size({"width": 1440, "height": 1050})
            table.locator("tbody tr").first.scroll_into_view_if_needed()
            link = table.locator("td.tp-preview button:has(svg)").first
            expect(link).to_be_visible(timeout=60000)
            row = link.locator("xpath=ancestor::tr")
            geometry = "svg => [svg.getAttribute('viewBox'), svg.innerHTML.length, svg.querySelectorAll('line, path, text').length]"
            thumb = link.locator("svg").evaluate(geometry)
            assert thumb[0] and thumb[2], thumb
            link.focus()
            large = row.locator(".tp-enlarged")
            expect(large).to_be_visible()
            assert large.locator("svg").evaluate(geometry) == thumb
            link.press("Escape")
            expect(large).to_be_hidden()
            pg.set_viewport_size({"width": 1280, "height": 800})
        step("a product preview draws the parent and enlarges it on focus", preview)

        def product():
            table.locator("td:first-child button").filter(has_text="TP 333").focus(); pg.keyboard.press("Enter"); pg.locator(".flow-inspector").get_by_role("button", name="All details").click(); read()
            title = one.get_by_role("heading", level=2); expect(title).to_have_text("TP 333"); expect(title).to_be_focused(); assert table.is_hidden()
            facts = one.locator(".flow-facts"); expect(facts).to_contain_text("+O, +15.99"); expect(facts).to_contain_text("Hydroxylation")
            expect(facts.get_by_text("glucuronide loss in the MS2", exact=True)).to_have_count(1); expect(facts.get_by_text("Note", exact=True)).to_have_attribute("title", "Not used in the score")
            panel = one.locator(".flow-tps")
            expect(panel.locator(SAID)).to_be_visible(timeout=60000)
            if not panel.locator(SAID).inner_text().startswith("One structure"):
                select = panel.get_by_role("combobox", name="Alternative structures by relative support")
                expect(select).to_have_value("")
                expect(panel.locator(".tp-molecule")).to_contain_text("Choose an alternative")
                expect(panel.locator(PEAKS + ", .tp-molecule svg, [aria-pressed=true]")).to_have_count(0)
                select.select_option(index=0)
            expect(one.locator(".flow-tps .tp-molecule svg")).to_be_visible(timeout=60000)
            for title in ("Chromatogram", "Proposed structures", "Areas", "Isotopes"): expect(one.get_by_role("heading", name=title, exact=True)).to_have_count(1)
            assert one.locator(".flow-ms2, .flow-zone").count() == 0      # the same spectrum and the same place are not shown twice
            assert one.locator(".flow-figure svg").count() >= 4 and one.get_by_role("heading", name="Area over time", exact=True).count() == 1
            expect(one.locator(".flow-inspect polyline[stroke-dasharray]")).to_be_visible()
            text = one.inner_text()
            for once in ("333.15", "15.99", "Hydroxylation", "Reaction", "glucuronide loss"): assert text.count(once) == 1, (once, text.count(once))
            for never in ("HRMS-", "Row ID", "undefined", "null", "NaN", " · "): assert never not in text, never
        step("a product: its change, its spectrum, its structure and its areas, each datum once", product)

        def structures():
            part = one.locator(".flow-tps"); said = part.locator(SAID); expect(said).to_contain_text(re.compile("^(One structure|Region|Not decided)")); expect(said).to_contain_text("Level 3")
            buttons = part.locator(".tp-list button"); shares = [int(re.search(r"(\d+)%", x).group(1)) for x in buttons.all_inner_texts()]
            assert len(shares) > 1 and shares == sorted(shares, reverse=True), shares
            assert part.locator(".tp-keys button").count() >= 3 and "NaN" not in part.inner_text()
            lit = lambda: part.evaluate("p => ({ peaks: p.querySelectorAll('.tp-peak.on').length, rows: p.querySelectorAll('tr.on').length, atoms: p.querySelectorAll('circle.tp-piece').length, all: p.querySelectorAll('.tp-atom').length })")
            # a peak to its piece, from the table and from the spectrum
            row = part.locator("tr[data-key^='0:']").first; row.locator("button").focus(); pg.keyboard.press("Enter"); x = lit(); assert x["peaks"] == x["rows"] == 1 and 0 < x["atoms"] < x["all"], x
            assert row.locator("button").get_attribute("aria-pressed") == "true"
            # the line under the table for the ion pointed at: the parent ion it keeps or moves and the groups its loss points to, or nothing when no evidence names it
            link = part.locator(".tp-ion-link"); expect(link).to_have_attribute("role", "status"); pg.wait_for_timeout(1500); said_of = link.inner_text(); assert said_of == "" or re.search(r"parent ion|If the formula", said_of), said_of
            pg.keyboard.press("Enter"); one.get_by_role("heading", level=2).hover(); assert lit()["atoms"] == 0
            dot = part.locator(".tp-peak.for[data-side='0'] circle").first; dot.scroll_into_view_if_needed(); place = dot.bounding_box(); pg.mouse.move(place["x"] + 3, place["y"] + 20); x = lit(); assert x["peaks"] == 1 and x["atoms"] > 0, x
            # an atom to its peaks, with the pointer and with the keys
            atoms = part.locator(".tp-atom"); atoms.nth(3).hover(); x = lit(); assert x["atoms"] == 1 and x["peaks"] == x["rows"] > 0, x
            atoms.first.focus(); pg.keyboard.press("ArrowRight"); expect(atoms.nth(1)).to_be_focused(); assert re.match(r"Atom 2 of \d+, peaks: \d+$", atoms.nth(1).get_attribute("aria-label"))
            # another structure: its own drawing and its own peaks
            before = part.locator(PEAKS).inner_text(); first = part.locator(".tp-molecule svg").evaluate("s => s.outerHTML"); buttons.nth(1).click(); expect(buttons.nth(1)).to_have_attribute("aria-pressed", "true")
            pg.wait_for_function("(() => !!document.querySelector('.flow-tps .tp-molecule svg'))()"); lib.hold(pg, 500)
            assert part.locator(".tp-molecule svg").evaluate("s => s.outerHTML") != first and part.locator(PEAKS).inner_text() != before
            buttons.first.click()
        step("the structures: a peak lights its piece, an atom its peaks, with the pointer and the keys; each structure has its own", structures)

        def alternatives():
            parent = one.locator(".tp-parent svg")
            expect(parent).to_have_accessible_name("Original parent")
            expect(parent.locator(".tp-change, .tp-atom, .tp-piece")).to_have_count(0)
            original = parent.evaluate("s => s.outerHTML")
            select = one.get_by_role("combobox", name="Alternative structures by relative support")
            expect(one.locator(".tp-support")).to_contain_text("Relative support")
            expect(one.locator(".flow-facts")).to_contain_text("Reaction hypothesis")
            options = select.locator("option")
            excluded = options.filter(has_text="Excluded").count()
            assert excluded > 0 and options.count() == one.locator(".tp-list button").count() + excluded
            select.press("End")
            expect(select).to_be_focused()
            expect(select.locator("option:checked")).to_contain_text("Excluded")
            expect(one.get_by_role("region", name="Peaks of the MS²")).to_contain_text("No fragment assignments available")
            expect(one.locator(".tp-molecule svg")).to_be_visible()
            expect(one.locator(".tp-molecule .tp-atom, " + PEAKS)).to_have_count(0)
            assert parent.evaluate("s => s.outerHTML") == original
            select.press("Home")
            expect(one.locator(".tp-list button").first).to_have_attribute("aria-pressed", "true")
            expect(one.locator(PEAKS)).to_be_visible()
        step("all alternatives stay accessible without assigning a site to the original parent", alternatives)

        def scheme():
            part = one.locator("details", has=pg.locator("summary", has_text="Transformation scheme")); expect(part).to_have_count(1); assert not part.evaluate("d => d.open")
            part.locator("summary").click(); svg = part.locator(".flow-scheme svg"); expect(svg).to_be_visible(); assert svg.evaluate("s => s.getBoundingClientRect().width > 300 && s.querySelectorAll('text').length > 2")
        step("a product: the transformation scheme waits closed and shows the figure of the run", scheme)

        def copies():
            whole = press("Copy")["text/plain"]; assert whole.startswith("Name\tTP 333\n") and "From the parent\t+O, +15.99" in whole and "Note\tglucuronide loss in the MS2" in whole, whole
            assert press("Copy m/z")["text/plain"].startswith("333.15")
            rows = press("Copy table")["text/plain"].split("\n"); assert rows[0] == "Sample\tArea\tOf parent" and len(rows) == 3 and rows[2].startswith("10\u00a0min\t"), rows
            assert press("Copy figure")["image/png"] > 5000
        step("the copies: the compound, its m/z, the table of the areas, a figure", copies)

        def along():
            place = one.locator(".flow-nav"); before = place.inner_text()
            one.get_by_role("button", name="Previous compound").click(); read(); assert place.inner_text() != before and one.get_by_role("heading", level=2).inner_text() != "TP 333"
            expect(one.get_by_text("loss in the MS2")).to_have_count(0)
            after = one.get_by_role("button", name="Next compound"); after.focus(); pg.keyboard.press("Enter"); read(); expect(after).to_be_focused(); expect(one.get_by_role("heading", level=2)).to_have_text("TP 333")
            for w, h in ((1440, 900), (1024, 768), (768, 1024), (390, 844)):
                pg.set_viewport_size({"width": w, "height": h}); pg.evaluate("() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
                assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), w
            pg.set_viewport_size({"width": 1280, "height": 800})
        step("the arrows go along the table; nothing is cut on a desktop, a tablet and a phone", along)

        def broken():
            # the calculation breaks once: the MS2 stays with the reason, and Try again brings the structures in their place
            # Reading the signal can finish before the parent trace. Only fail the returning product.
            expect(one.locator(".flow-tps")).to_be_visible(timeout=60000)
            target = one.get_by_role("heading", level=2).inner_text()
            one.get_by_role("button", name="Previous compound").click(); read()
            pg.evaluate("""target => {
                const s = QTOOLS.guided.structures, real = s.answer;
                s.answer = (row, data, ...rest) => {
                    if (data.name(row).name !== target) return real(row, data, ...rest);
                    s.answer = real;
                    return Promise.reject(Error('worker'));
                };
            }""", target)
            one.get_by_role("button", name="Next compound").click()
            again = one.get_by_role("button", name="Try again"); expect(one.locator(".flow-tps")).to_contain_text("The calculation did not finish"); expect(one.locator(".flow-ms2")).to_be_visible(); expect(one.locator(".flow-areas")).to_be_visible()
            again.press("Enter"); expect(one.locator(".flow-tps .tp-grid")).to_be_visible(timeout=60000)
            expect(again).to_have_count(0); expect(one.locator(".flow-ms2")).to_have_count(0); assert one.locator(".flow-tps").count() == 1 and pg.evaluate("!!document.activeElement.closest('.flow-tps')")
            # without its spectrum the same product shows the reason and no structure
            pg.evaluate("() => { const u = QTOOLS.guided, read = u.traces.read; u.traces.read = async (...x) => { u.traces.read = read; const got = await read(...x); return { ...got, doc: { ...got.doc, ms2: null } }; }; }")
            one.get_by_role("button", name="Previous compound").click(); read(); pg.evaluate("() => { const u = QTOOLS.guided, read = u.traces.read; u.traces.read = async (...x) => { u.traces.read = read; const got = await read(...x); return { ...got, doc: { ...got.doc, ms2: null } }; }; }")
            one.get_by_role("button", name="Next compound").click(); read(); expect(one.locator(SAID)).to_have_text("No MS² spectrum", timeout=60000)
            expect(one.locator(".flow-tps :is(svg, button)")).to_have_count(0)
            for w, h in ((1440, 900), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h}); pg.evaluate("() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))"); assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), w
            pg.set_viewport_size({"width": 1280, "height": 800})
            # at unit resolution the page keeps the MS2 and marks on the parent the part that changed, with no structure of the product
            pg.evaluate("() => { const s = QTOOLS.guided.structures, real = s.answer; s.answer = async () => { s.answer = real; return { why: 'unit', zone: { atoms: [0, 1], probability: .95 } }; }; }")
            one.get_by_role("button", name="Previous compound").click(); read(); pg.evaluate("() => { const s = QTOOLS.guided.structures, real = s.answer; s.answer = async () => { s.answer = real; return { why: 'unit', zone: { atoms: [0, 1], probability: .95 } }; }; }")
            one.get_by_role("button", name="Next compound").click(); read(); expect(one.locator(".flow-tps " + SAID)).to_have_text("Not proposed at unit resolution", timeout=60000)
            where = one.locator("section", has=pg.locator(".flow-zone")); expect(where.locator(".tp-said")).to_have_text("Region, 95%"); expect(where.locator(".flow-zone svg")).to_be_visible()
            expect(one.locator(".flow-tps :is(svg, button)")).to_have_count(0); expect(one.locator(".flow-ms2")).to_be_visible()
            if os.environ.get("MZLAB_SHOT"): one.screenshot(path=os.environ["MZLAB_SHOT"])
        step("no structure: the page says why, asks again when the calculation broke, and at unit resolution marks only where the parent changed", broken)

        def spectrum():
            chart, part = one.locator(".flow-pick"), one.locator(".flow-scan")
            expect(part).to_be_hidden()
            chart.scroll_into_view_if_needed(); window, plot = chart.locator("rect.window").first.bounding_box(), chart.locator("svg").first.bounding_box(); at = (window["x"] + window["width"] / 2, plot["y"] + plot["height"] * .45)      # inside the peak
            # passing over it says only the minutes
            pg.mouse.move(*at); expect(chart.locator(".flow-over text")).to_have_text(re.compile("^\\d+\\.\\d\\d\u00a0min$")); assert chart.locator(":not(rect.window) > title").count() == 0      # only the window bars under the plot have a tooltip of their own
            pg.mouse.click(*at); title, canvas = part.get_by_role("heading", level=3), part.locator("canvas")
            expect(title).to_have_text(re.compile("^Mass spectrum at \\d+\\.\\d\\d min$")); expect(canvas).to_be_visible()
            ink = "c => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i]) n++; return n; }"
            assert canvas.evaluate(ink) > 500
            files = part.get_by_role("group", name="File of the spectrum").get_by_role("button"); expect(files).to_have_count(2)
            other = files.and_(part.locator("[aria-pressed=false]")); name = other.inner_text(); other.press("Enter"); expect(part.get_by_role("button", name=name, exact=True)).to_have_attribute("aria-pressed", "true")
            # zoom: a drag, the keys, and the way back
            canvas.scroll_into_view_if_needed(); whole = canvas.get_attribute("data-range"); c = canvas.bounding_box()
            pg.mouse.move(c["x"] + c["width"] * .3, c["y"] + 100); pg.mouse.down(); pg.mouse.move(c["x"] + c["width"] * .6, c["y"] + 100, steps=4); pg.mouse.up()
            width = lambda: float(canvas.get_attribute("data-range").split()[1]) - float(canvas.get_attribute("data-range").split()[0]); full = float(whole.split()[1]) - float(whole.split()[0])
            assert width() < full * .5, (whole, canvas.get_attribute("data-range"))
            part.get_by_role("button", name="Full range").click(); expect(canvas).to_have_attribute("data-range", whole)
            canvas.press("+"); assert width() < full; canvas.press("Escape"); expect(canvas).to_have_attribute("data-range", whole); expect(one).to_be_visible()
            # the keys walk the chromatogram scan by scan
            chart.focus(); now = lambda: float(chart.get_attribute("aria-valuenow")); first = now(); pg.keyboard.press("ArrowRight"); assert now() > first; lib.hold(pg, 500)
            second = chart.get_attribute("aria-valuenow"); pg.keyboard.press("ArrowRight"); lib.hold(pg, 500); pg.keyboard.press("ArrowLeft"); expect(chart).to_have_attribute("aria-valuenow", second); expect(chart).to_be_focused()
            # a mark says where an MS2 was taken, and gives it
            bars = chart.locator("rect.window"); expect(bars.first).to_be_attached(); assert 1 <= bars.count() <= 2      # one window per sample with an area, in place of the grey band
            expect(bars.first.locator("title")).to_have_text(re.compile("area above the base from [0-9.]+ to [0-9.]+ min$")); expect(chart.locator("rect.band")).to_have_count(0)
            mark = chart.locator(".flow-ms2mark").first; expect(mark).to_be_attached(); mark.scroll_into_view_if_needed(); m = mark.bounding_box(); pg.mouse.click(m["x"] + m["width"] / 2, m["y"] + m["height"] / 2)
            expect(title).to_have_text(re.compile("^MS² at ")); assert canvas.evaluate(ink) > 200
            part.get_by_role("button", name="MS", exact=True).click(); expect(title).to_have_text(re.compile("^Mass spectrum at "))
            if os.environ.get("MZLAB_SHOT_SCAN"): one.screenshot(path=os.environ["MZLAB_SHOT_SCAN"])
        step("a click on the chromatogram gives the spectrum of that time, with zoom, keys and the MS2 marks", spectrum)

        def windows():
            # two samples integrated over different windows: each bar has its own place, and at unit resolution the tooltip says what the curve sums
            bars = pg.evaluate("""() => { const t = (name, lo, hi, da) => ({ name, colour: '#36c', rt: [4, 5, 6], y: [0, 100, 0], lo, hi, da });
                const svg = QTOOLS.guided.figures.signal(400, 180, [t('A', 4.6, 5.2, 0), t('B', 4.9, 5.6, 0.5)], { rt: 5, lo: 4.7, hi: 5.4 });
                return [...svg.querySelectorAll('rect.window')].map(r => [+r.getAttribute('x'), +r.getAttribute('width'), r.textContent]); }""")
            assert len(bars) == 2 and bars[0][0] < bars[1][0] and bars[0][1] < bars[1][1], bars
            assert bars[0][2] == "A: area above the base from 4.60 to 5.20 min" and bars[1][2] == "B: area above the base from 4.90 to 5.60 min; the curve is m/z ± 0.5 Da", bars
        step("each sample has the window it was integrated over", windows)

        def data():
            one.get_by_role("button", name="Open in Data").click()
            pg.wait_for_function("S.view === 'data' && E.panels.some(p => p.type === 'xic' && p._a)", timeout=60000); lib.hold(pg, 1500)   # past the moment when the page goes to the block of a file
            seen, files = pg.evaluate("(() => { const p = E.panels.filter(q => q.type === 'xic').at(-1), r = p.el.getBoundingClientRect(); return [r.top < innerHeight - 100 && r.bottom > 100, plotFiles(p).length]; })()"); assert seen and files == 2, (seen, files)
            pg.locator('#nav button[data-v="flow"]').click(); expect(one).to_be_visible()
            one.get_by_role("button", name="Results").click(); expect(one).to_have_count(0); assert pg.evaluate("document.activeElement.textContent").startswith("TP 333")
        step("Open in Data shows the XIC of every file; Results goes back to the row", data)

        def card():
            # the table gives the card a place; here the test does, with what the page of the row is given
            pg.evaluate("() => { const c = QTOOLS.guided.compound, real = c.open; c.open = (from, rows, at, known) => { c.open = real; window.__row = { rows, at, known }; }; }")
            table.locator("tr[data-uid] button").filter(has_text=re.compile("^TP 333")).first.click(); pg.locator(".flow-inspector").get_by_role("button", name="All details").click(); pg.wait_for_function("window.__row")
            pg.evaluate("() => { const { rows, at, known } = window.__row, host = document.createElement('div'); host.id = 'side'; host.style.cssText = 'width:410px;max-width:410px;justify-self:start;box-sizing:border-box;padding:12px'; document.querySelector('#flow-review').prepend(host); window.__back = 0; rows[at].sample_to_blank = 3200; host.append(QTOOLS.guided.compound.page(rows[at], known(rows[at]), { back: () => { window.__back++; }, step: () => {}, n: at, of: rows.length })); }")
            side = pg.locator("#side .flow-card"); expect(side.get_by_role("heading", level=2)).to_have_text("TP 333"); expect(side.get_by_text("3200×", exact=True)).to_have_count(1)
            expect(side.locator(".flow-pick svg")).to_be_visible(); expect(side.locator(".flow-scan canvas")).to_be_visible(); expect(side.locator(".flow-scan h3")).to_have_text(re.compile("^Mass spectrum at "))
            expect(side.get_by_role("heading", name="Area over time")).to_be_visible(); expect(side.locator(".flow-card-structure svg")).to_be_visible(timeout=60000)
            # not decided: the parent with no mark, the change and its mass; the reason is only in the tooltip
            where = side.locator(".flow-card-structure"); expect(where).to_have_attribute("title", "Not decided"); expect(where.locator(".tp-change, .tp-atom, .tp-piece")).to_have_count(0)
            expect(where).to_contain_text("+O"); expect(where).to_contain_text("+15.99"); expect(where.locator("svg")).to_have_accessible_name("Original parent"); assert "Not decided" not in side.inner_text()
            areas = side.locator("details:has(.flow-areas)"); expect(areas.locator(".flow-areas")).to_be_hidden(); areas.locator("summary").press("Enter"); expect(areas.locator(".flow-areas")).to_be_visible()
            assert side.evaluate("e => e.scrollWidth <= e.clientWidth")
            if os.environ.get("MZLAB_SHOT_CARD"): side.screenshot(path=os.environ["MZLAB_SHOT_CARD"])
            side.get_by_role("button", name="Close the card").press("Enter"); assert pg.evaluate("window.__back") == 1
        step("the card of a row shows signal, spectrum, areas over time and the changed zone, and closes", card)

        def past():
            # 101 rows and a table that draws them a hundred at a time: back from the last one, its row is drawn and has the focus
            pg.evaluate("""() => { const { rows, at, known } = window.__row, many = Array.from({ length: 101 }, (_, i) => ({ ...rows[at], row_uid: 'many-' + i }));
                const host = document.createElement('dialog'), grid = document.createElement('table'), more = document.createElement('button'); host.id = 'many';
                const draw = (from, to) => { for (const r of many.slice(from, to)) { const tr = grid.insertRow(), b = document.createElement('button'); tr.dataset.uid = r.row_uid; b.textContent = r.row_uid; tr.insertCell().append(b); } };
                draw(0, 100); more.onclick = () => { draw(100, 200); more.hidden = true; }; host.append(grid, more); document.body.append(host); host.show();
                return QTOOLS.guided.compound.open(grid.rows[99].querySelector('button'), many, 99, known); }""")
            last = pg.locator("#many .flow-one"); expect(last).to_be_visible()
            last.locator('[data-go="1"]').click(); last.locator("h2").press("Escape"); expect(last).to_have_count(0)
            expect(pg.locator('#many tr[data-uid="many-100"] button')).to_be_focused(); pg.evaluate("document.querySelector('#many').remove()")
        step("back from a compound past the first hundred rows, its own row has the focus", past)
        b.close()
finally: srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for name, state in steps: print(f"{state:4} {name}")
print("page errors:", errs or "none")
sys.exit(1 if errs or any(s != "ok" for _, s in steps) else 0)
