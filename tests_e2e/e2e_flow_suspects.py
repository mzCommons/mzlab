"""The suspect lists of the Identify step (#7521), with the real engine: unit-resolution files cannot have them; on the accurate-mass examples a list adds `screen.suspects` to the run and its record,
the rows with the mass of a suspect have their own tab, the page of a compound names the suspects and the signal keeps its own name; a new run keeps the list, and without it the step leaves the run.
The list is made here from a mass of the table, with invented names and formulas. Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_suspects.py"""
# covers: flow/lazy/flow-button-suspects.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-result.js, flow/lazy/flow-web-prov.js
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_suspects_"))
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
            card = review.get_by_role("tab", name=re.compile("^Identify")); card.click()
            return pg, review, review.get_by_label("Lists to search by mass"), card
        def unit():
            pg, _, pick, _ = visit(["FullScan-0min.mzML"]); expect(pick).to_be_disabled(); pg.close()
        step("unit-resolution files cannot have a suspect list", unit)
        pg, review, pick, card = visit(["HRMS-0min.mzML", "HRMS-10min.mzML"]); start = review.get_by_role("button", name="Start", exact=True); again = review.get_by_role("button", name=re.compile("^New run|^Run again|^Back"))
        rows = review.locator(".flow-table tbody tr"); csv = tmp / "list.csv"
        read = lambda name: pg.evaluate("n => FLOW.batch.read('g1/run/' + n).then(t => typeof t === 'string' ? t : new TextDecoder().decode(t))", name)
        def listed():
            expect(pick).to_be_enabled(); start.click(); expect(rows.first).to_be_visible(timeout=120000); expect(review.get_by_role("button", name=re.compile("^Suspects"))).to_have_count(0)
            head, first = read("csv.csv").splitlines()[:2]; mass = float(first.split(",")[head.split(",").index("mz")]) - 1.007276
            csv.write_text(f"name,inchikey,formula,mass\nAlpha,AAAAAAAAAAAAAA-AAAAAAAAAA-N,C2H6O,{mass}\nBeta,BBBBBBBBBBBBBB-BBBBBBBBBB-N,C2H6O,{mass}\nAbsent,CCCCCCCCCCCCCC-CCCCCCCCCC-N,CH4O,1999.9\n", encoding="utf-8")
            again.first.click(); card.click(); pick.set_input_files(str(csv)); expect(card).to_contain_text("suspects"); expect(start).to_be_enabled()
        step("a run without a list has no suspects; a list goes in the settings", listed)
        def run():
            start.click(); tab = review.get_by_role("button", name=re.compile(r"^Suspects \(\d+\)")); expect(tab).to_be_visible(timeout=120000)
            sus = json.loads(read("prov.json"))["activity"]["sus"]; assert sus["step"] == "screen.suspects@1" and sus["params"]["ppm"] == 5, sus
            hits = json.loads(read("sus.json"))["hits"]; assert all(h["presence"]["samples"]["files"] == 2 and h["presence"]["blanks"]["files"] == 0 for h in hits), hits[0]; tab.click(); expect(rows).to_have_count(len({h["feature"] for h in hits}))
            expect(rows.first).to_contain_text("2 suspects"); name = rows.first.get_by_role("button").first; assert "Alpha" not in name.inner_text(), "a mass was used as the name of the signal"
            name.click(); review.locator(".flow-inspector").get_by_role("button", name="All details").click(); review.locator(".flow-more summary", has_text="Suspects with this mass").click(); expect(review.locator(".flow-more li", has_text=re.compile(r"^Alpha / Beta, C2H6O, \[M.*\].?, [+\u2212]?\d\.\d\sppm$")).first).to_be_visible(); pg.keyboard.press("Escape"); expect(review.locator(".flow-one")).to_have_count(0)
        step("the run records the step, its rows have a tab, and the page of a compound names the suspects", run)
        def blanks():
            said = pg.evaluate("""() => [[1.24, 0], [31.6, 0], [null, 0], [null, 2]].map(([blank_fold, not_measured]) => QTOOLS.guided.suspects.one({ formula: "C2H6O", adduct: "[M+H]+", delta_ppm: 0, level: 5,
                candidates: [{ name: "Alpha", fragments_listed: 0 }], presence: { blanks: { files: 2, not_measured }, blank_fold } }).textContent.split("ppm")[1])""")
            assert said == [", 1.2 times the blanks", ", 32 times the blanks", ", not in the blanks", ""], said
        step("a suspect says what the blanks have of it, and nothing when no blank measured it", blanks)
        def polymer():
            said = pg.evaluate("""() => {
                const hit = (feature, n) => ({ feature, mz: 100 * feature, rt: feature, formula: `C${2 * n}H${4 * n + 2}O`, adduct: "[M+H]+", delta_ppm: 0, level: 5, candidates: [{ name: `Polyx n=${n} (H, OH)`, fragments_listed: 0 }] });
                const doc = { hits: [hit(1, 3), hit(2, 4), hit(3, 6), hit(4, 9)], series: [{ polymer: "Polyx", adduct: "[M+H]+", rt: "rises", members: [{ n: 3, feature: 1 }, { n: 4, feature: 2 }, { n: 6, feature: 3 }] }] };
                const found = QTOOLS.guided.suspects.found([{ name: "sus.json", text: JSON.stringify(doc) }]);
                return [2, 4].map(k => QTOOLS.guided.suspects.one(found({ mz: 100 * k, rt: k })[0]).textContent.split("ppm")[1]);
            }""")
            assert said == [", in a series, n = 3, 4, 6, later as n grows", ""], said
        step("an oligomer of a series says the lengths of the chains, and one alone does not", polymer)
        def off():
            again.first.click(); card.click(); expect(card).to_contain_text("suspects"); assert pick.evaluate("p => p.files[0].name") == "list.csv"
            review.get_by_role("button", name="Reset").click(); expect(card).not_to_contain_text("suspects"); expect(start).to_be_enabled()
        step("a new run starts from the same list, and Reset takes it away", off)
        def product():
            pg, review, pick, _ = visit(["HRMS-0min.mzML", "HRMS-10min.mzML"], True); known = tmp / "products.csv"; known.write_text("name,inchikey,formula\nGamma,GGGGGGGGGGGGGG-GGGGGGGGGG-N,C13H24N4O4S\n", encoding="utf-8")
            pick.set_input_files(str(known)); go = review.get_by_role("button", name="Start", exact=True); expect(go).to_be_enabled(); go.click()
            name = review.get_by_role("button", name=re.compile("^TP 333")); name.first.wait_for(timeout=120000); expect(review.locator("tr", has=pg.get_by_role("button", name=re.compile("^TP 333"))).first).to_contain_text("1 suspect"); name.first.click(); review.locator(".flow-inspector").get_by_role("button", name="All details").click()
            one = review.locator(".flow-one"); one.locator("summary", has_text="Suspects with this mass").click(); expect(one.locator("li", has_text="Gamma, C13H24N4O4S")).to_be_visible(); pg.close()
        step("with a molecule, a product names the suspects of its own signal", product)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
