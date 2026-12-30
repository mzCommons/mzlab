"""The ticks of the Identify step (#7521) that look for known contaminants and for chlorine, bromine and the homologous series, with the real engine: unit-resolution files cannot have them; Select all
ticks them with the formulas and Clear all takes them away; the run and its record have the steps, the contaminants have a tab, a word under the name and a line in the page of the compound, and the signal
keeps its own name; a molecule search finds them by m/z and RT. Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_traits.py"""
# covers: flow/lazy/flow-button-traits.js, flow/lazy/flow-button-rows.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-compound.js, flow/lazy/flow-web-prov.js
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_traits_"))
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
            review.get_by_role("tab", name=re.compile("^Identify")).click(); box = review.get_by_role("group", name="Also look for")
            return pg, review, box, review.get_by_role("tab", name=re.compile("^Identify"))
        def unit():
            pg, _, box, _ = visit(["FullScan-0min.mzML"])
            for tick in box.get_by_role("checkbox").all()[:3]: expect(tick).to_be_disabled()
            pg.close()
        step("unit-resolution files cannot have them", unit)
        pg, review, box, card = visit(["HRMS-0min.mzML", "HRMS-10min.mzML"]); start = review.get_by_role("button", name="Start", exact=True)
        rows = review.locator(".flow-table tbody tr")
        read = lambda page, name: page.evaluate("n => FLOW.batch.read('g1/run/' + n).then(t => typeof t === 'string' ? t : new TextDecoder().decode(t))", name)
        def ticks():
            box.get_by_role("button", name="Select all").click(); expect(box.get_by_role("checkbox", checked=True)).to_have_count(5); expect(card).to_contain_text("possible formulas, contaminants, Cl and Br, trend, values to check")
            box.get_by_role("button", name="Clear all").click(); expect(box.get_by_role("checkbox", checked=True)).to_have_count(0); expect(card).not_to_contain_text("contaminants")
            box.get_by_role("checkbox", name="Known contaminants").check(); box.get_by_role("checkbox", name=re.compile("^Chlorine")).check(); expect(card).to_contain_text("contaminants, Cl and Br"); expect(start).to_be_enabled()
        def unit_of_the_series():
            line = box.locator(".flow-unit"); pick = line.get_by_label("Repeating unit", exact=True); formula = line.get_by_label("Formula of the repeating unit")
            expect(pick).to_have_value("both"); expect(formula).to_be_hidden(); pick.select_option(label="Other formula"); expect(formula).to_be_focused(); formula.fill("PEG"); formula.press("Tab")
            expect(line.get_by_role("alert")).to_contain_text('"PEG" is not a repeating unit'); expect(formula).to_have_attribute("aria-invalid", "true"); expect(start).to_be_disabled()
            formula.fill("C2H4O"); formula.press("Tab"); expect(start).to_be_enabled(); expect(line.get_by_role("alert")).to_have_text("")
        step("Select all ticks every search, Clear all takes them away, each one has its tick", ticks)
        step("the series takes any formula; a text that is none is said and stops Start", unit_of_the_series)
        def run():
            start.click(); tab = review.get_by_role("button", name=re.compile(r"^Contaminants \(\d+\)")); expect(tab).to_be_visible(timeout=120000)
            done = json.loads(read(pg, "prov.json"))["activity"]; assert done["bkg"]["step"] == "table.background@1" and done["hal"]["step"] == "table.halogen@1", list(done)
            hal = json.loads(read(pg, "hal.json"))["params"]; assert (hal["series"], hal["max_missing"]) == ("C2H4O", 1), hal
            listed = json.loads(read(pg, "bkg.json"))["rows"]; assert listed; tab.click(); expect(rows).to_have_count(len(listed)); expect(rows.first.locator("small", has_text=re.compile(r"^Contaminant[:?] "))).to_be_visible()
            name = rows.first.get_by_role("button").first; assert "Contaminant" not in name.inner_text(), "a contaminant was used as the name of the signal"
            name.click(); review.locator(".flow-inspector").get_by_role("button", name="All details").click(); expect(review.locator(".flow-facts dt", has_text=re.compile("ontaminant$"))).to_have_count(1); pg.keyboard.press("Escape"); expect(review.locator(".flow-one")).to_have_count(0)
        step("the run records the steps; the contaminants have a tab, a word on the row and a line in the page of the compound", run)
        def product():
            pg, review, box, _ = visit(["HRMS-0min.mzML", "HRMS-10min.mzML"], True); box.get_by_role("button", name="Select all").click(); go = review.get_by_role("button", name="Start", exact=True); expect(go).to_be_enabled(); go.click()
            tab = review.get_by_role("button", name=re.compile(r"^Contaminants \((\d+)\)")); expect(tab).to_be_visible(timeout=120000); listed = json.loads(read(pg, "bkg.json"))["rows"]; assert tab.inner_text() == f"Contaminants ({len(listed)})", tab.inner_text(); pg.close()
        step("with a molecule, the contaminants are the same signals", product)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
