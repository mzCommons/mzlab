"""The tick of the possible formulas in the Identify step (#7521), with the real engine: unit-resolution files cannot have it and it says why; on the accurate-mass examples it starts at 5 ppm,
adds `formula.ms1` to the run and its record, and an open row lists the formulas with their mass error and never as the name of the signal; unticked, the step leaves the run.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_formulas.py"""
# covers: flow/lazy/flow-views-classes.js, flow/lazy/flow-button-rows.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-result.js, flow/lazy/flow-web-prov.js
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_formulas_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

DEMO = ROOT / "mzlab" / "web" / "esempi"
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
        def visit(names, molecule=False):
            """A page with these example files open and the Flow page on its settings, for all the signals or for the molecule of the files."""
            pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(DEMO / n) for n in names])
            pg.wait_for_function(f"typeof E !== 'undefined' && E.files && E.files.length >= {len(names)}"); pg.locator("#flow-start").click()
            review = pg.locator("#flow-review"); molecule or review.get_by_label("All signals").check(); expect(review.get_by_role("button", name="Start", exact=True)).to_be_enabled()
            review.get_by_role("tab", name=re.compile("^Identify")).click()
            return pg, review, review.get_by_role("checkbox", name="Possible formulas"), review.get_by_role("spinbutton", name="Possible formulas")
        def unit():
            pg, _, tick, _ = visit(["FullScan-0min.mzML"]); expect(tick).to_be_disabled(); expect(tick).to_have_attribute("title", re.compile("accurate-mass")); pg.close()
        step("unit-resolution files cannot have the formulas and the tick says why", unit)
        pg, review, tick, ppm = visit(["HRMS-0min.mzML", "HRMS-10min.mzML"]); start = review.get_by_role("button", name="Start", exact=True); card = review.get_by_role("tab", name=re.compile("^Identify"))
        def on():
            expect(tick).not_to_be_checked(); expect(ppm).to_be_disabled(); tick.focus(); pg.keyboard.press("Space"); expect(tick).to_be_checked(); expect(ppm).to_have_value("5"); expect(start).to_be_enabled()
            expect(card).to_contain_text("possible formulas")
        step("on accurate-mass files the tick turns on from the keyboard, at 5 ppm", on)
        def run():
            # keep the way from a point to its row that the page gives the view, for the step on the element classes
            pg.evaluate("""() => { let real = FLOW.classesBox;
                Object.defineProperty(FLOW, 'classesBox', { configurable: true, set: v => { real = v; }, get: () => real && ((host, files, pick) => { window.__pick = pick; real(host, files, pick); }) }); }""")
            start.click(); rows = review.locator(".flow-table tbody tr"); expect(rows.first).to_be_visible(timeout=120000)
            prov = pg.evaluate("FLOW.batch.read('g1/run/prov.json').then(t => typeof t === 'string' ? t : new TextDecoder().decode(t))"); frm = json.loads(prov)["activity"]["frm"]
            assert frm["params"]["tol_ppm"] == 5 and frm["estimates"] == {"ion": "scan polarity of the files"}, frm
            before = rows.first.inner_text(); rows.first.get_by_role("button").first.click(); one = review.locator(".flow-one"); review.locator(".flow-inspector").get_by_role("button", name="All details").click(); one.get_by_text("Possible formulas").click()
            listed = one.locator("li", has_text=re.compile(r"[+\u2212]\d\.\d ppm, \d+ % of the score")).count(); assert 0 < listed <= 5, listed; pg.keyboard.press("Escape"); expect(one).to_have_count(0)
            assert "ppm" not in before, "a formula was used as the name of the signal"
        step("the run records the step, and an open row lists the formulas and not as its name", run)
        def classes():
            prov = pg.evaluate("FLOW.batch.read('g1/run/prov.json').then(t => typeof t === 'string' ? t : new TextDecoder().decode(t))"); made = json.loads(prov)["activity"]
            assert "cls" in made, list(made)
            for name in ("cls.classes.samples.csv", "cls.classes.features.csv", "cls.classes.xlsx"):
                assert name in prov, name
            box = review.locator(".flow-classes"); box.locator("summary").click(); plot = box.locator("svg.flx-vk"); expect(plot).to_be_visible()
            expect(box.locator(".vk-apart")).to_contain_text("with several formulas"); expect(box.locator(".vk-info")).to_contain_text("Count the first formula")
            # every mass of the examples has several formulas: the point is followed with one feature of the run given one formula
            pg.evaluate("""async () => {
                const read = async name => { const t = await FLOW.batch.read('g1/run/' + name); return typeof t === 'string' ? t : new TextDecoder().decode(t); };
                const lines = (await read('cls.classes.features.csv')).split('\\n'), cells = lines[1].split(',');
                cells.splice(1, 7, 'assigned', 'C6H6O', 'CHO', '0.1667', '1', '4', '-0.6667');
                lines[1] = cells.join(',');
                const host = document.querySelector('#flow-review .flow-classes'), pick = window.__pick;
                host.querySelector('div').replaceChildren();
                FLOW.drawClasses(host.querySelector('div'), { features: lines.join('\\n'), samples: await read('cls.classes.samples.csv'), onPick: pick });
            }""")
            area = lambda: plot.locator("circle.vk-pt")
            for name in ("HRMS-0min", "HRMS-10min"):
                box.locator("select").select_option(label=name)
                if area().count(): break
            assert area().count() == 1
            plot.focus(); pg.keyboard.press("ArrowRight"); expect(box.locator(".vk-info")).to_contain_text("O/C"); pg.keyboard.press("Enter")
            expect(review.locator(".flow-table tbody tr")).to_have_count(1)
        step("the element classes are written, drawn, and a point leads to its row", classes)
        def first():
            review.get_by_role("button", name=re.compile("^New run|^Run again|^Back")).first.click(); card.click(); review.get_by_label("Element classes: count the first of several formulas").check(); start.click()
            box = review.locator(".flow-classes"); box.locator("summary").click(); expect(box.locator(".vk-warning")).to_contain_text("not unique"); assert box.locator("circle.vk-several").count() > 0
            plot = box.locator("svg.flx-vk"); plot.focus(); pg.keyboard.press("ArrowRight"); expect(box.locator(".vk-info")).to_contain_text("first of"); pg.keyboard.press("Enter"); expect(review.locator(".flow-table tbody tr").first).to_be_visible()
            assert review.locator(".flow-table tbody tr").count() < 5
        step("counting the first formula draws hollow points, says how many are not unique, and a point leads to its row", first)
        def off():
            review.get_by_role("button", name=re.compile("^New run|^Run again|^Back")).first.click(); card.click(); expect(tick).to_be_checked(); tick.uncheck(); expect(start).to_be_enabled(); expect(card).not_to_contain_text("possible formulas")
        step("a new run starts from the same choice, and the tick turns off", off)
        def product():
            pg, review, tick, _ = visit(["HRMS-0min.mzML", "HRMS-10min.mzML"], True); tick.check(); go = review.get_by_role("button", name="Start", exact=True); expect(go).to_be_enabled(); go.click()
            name = review.get_by_role("button", name=re.compile("^TP 333")); name.first.wait_for(timeout=120000); name.first.click(); one = review.locator(".flow-one"); review.locator(".flow-inspector").get_by_role("button", name="All details").click(); one.get_by_text("Other formulas").click()
            items = one.locator("li", has_text="% of the score").all_inner_texts(); assert items and not any(x.startswith("C13H24N4O4S,") for x in items), items   # the ones of this signal, without the one in the title
            assert all(abs(float(re.search(r"([+\u2212]\d+\.\d) ppm", x)[1].replace("\u2212", "-"))) <= 5 for x in items), items; pg.close()
        step("with a molecule, a product lists the other formulas of its own signal", product)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
