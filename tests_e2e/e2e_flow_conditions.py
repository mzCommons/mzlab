"""The conditions of a study without times in Flow (#9285), with the real engine: the names of the files propose the conditions, shown as a proposal until the user confirms or changes them; the results have a
column with one mark per condition, the ratio to the control on demand from the keyboard, and the tab Only in treated; a series with times has none of it. The run folder has the bytes of `mzlab-cli flow batch`.
The table fits the desktop and the tablet in both orientations, in both themes. Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_conditions.py"""
# covers: flow/lazy/flow-button-conditions.js, flow/lazy/flow-button-files.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-compound.js, flow/lazy/flow-button-export.js, flow/lazy/flow-web-stat.js, flow/lazy/flow-web-prov.js
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

lib.AUTO_TIMES = False      # a study without times: the helper must not write them
step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_conditions_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from cli_cmd import cli_command
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

DEMO = ROOT / "mzlab" / "web" / "esempi"
SHOTS = os.environ.get("FLOW_CONDITIONS_SHOTS")      # a folder for the pictures of the sizes and themes
# the example files under the names of a study without times: one control, two conditions, one of them with a replicate
STUDY = {"XA_dark_1.mzML": "FullScan-0min.mzML", "XA_acid_1.mzML": "FullScan-10min.mzML", "XA_acid_2.mzML": "FullScan-15min.mzML", "XA_base_1.mzML": "FullScan-30min.mzML"}
(tmp / "in").mkdir()
for name, demo in STUDY.items(): shutil.copy(DEMO / demo, tmp / "in" / name)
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
        def visit(files):
            """A page with these files open and the Flow page on its settings, for all the signals."""
            pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(f) for f in files])
            pg.wait_for_function(f"typeof E !== 'undefined' && E.files && E.files.length >= {len(files)}"); pg.locator("#flow-start").click()
            review = pg.locator("#flow-review"); review.get_by_label("All signals").check(); expect(review.get_by_role("button", name="Start", exact=True)).to_be_enabled()
            return pg, review
        read = lambda page, name: page.evaluate("n => FLOW.batch.read('g1/run/' + n).then(t => typeof t === 'string' ? t : new TextDecoder().decode(t))", name)
        go = lambda review: review.get_by_role("button", name="Start", exact=True)
        def timed():
            pg, review = visit([DEMO / "FullScan-0min.mzML", DEMO / "FullScan-10min.mzML"])
            expect(review.locator(".flow-condition:visible")).to_have_count(0); expect(review.locator(".flow-proposal")).to_be_empty(); pg.close()
        step("a series with times has no conditions to set", timed)
        pg, review = visit([tmp / "in" / n for n in STUDY])
        name = lambda f: review.get_by_label("Condition of " + f)
        said = review.locator(".flow-proposal"); confirm = said.get_by_role("button", name="Confirm")
        def proposed():
            expect(said).to_contain_text("2 conditions, proposed from the file names")
            expect(name("XA_acid_2.mzML")).to_have_value("acid"); expect(name("XA_base_1.mzML")).to_have_value("base"); expect(name("XA_dark_1.mzML")).to_be_hidden()
            said.locator("summary").click(); expect(said).to_contain_text("acid: XA_acid_1.mzML, XA_acid_2.mzML. Control: XA_dark_1.mzML")
            if SHOTS: pg.screenshot(path=f"{SHOTS}/settings.png")
        step("the names propose the conditions and their control, and the page says that nobody confirmed them", proposed)
        def confirmed():
            confirm.focus(); pg.keyboard.press("Enter"); expect(confirm).to_have_count(0); expect(said).to_contain_text("2 conditions"); expect(said).not_to_contain_text("proposed"); expect(said.locator("summary")).to_be_focused()
            field = name("XA_base_1.mzML"); field.fill("base; strong"); field.press("Tab"); expect(field).to_have_value("base  strong"); expect(said).to_contain_text("base  strong: XA_base_1.mzML. Control: XA_dark_1.mzML")
            field.fill("base"); field.press("Tab"); expect(said).to_contain_text("base: XA_base_1.mzML"); expect(go(review)).to_be_enabled()
        step("Confirm and a new name work from the keyboard", confirmed)
        rows = review.locator(".flow-table tbody tr"); marks = review.locator(".flow-table .flow-marks"); tip = pg.locator(".flow-point")
        def run():
            go(review).click(); tab = review.get_by_role("button", name=re.compile(r"^Only in treated \(\d+\)")); expect(tab).to_be_visible(timeout=120000)
            doc = json.loads(read(pg, "cnd.json")); assert [c["name"] for c in doc["conditions"]] == ["acid", "base"] and doc["params"]["proposed"] is False, doc["conditions"]
            assert json.loads(read(pg, "prov.json"))["activity"]["cnd"]["step"] == "table.conditions@1"
            expect(review.locator(".flow-table thead th", has_text=re.compile("^Conditions$"))).to_have_count(1)
            expect(review.locator(".flow-conditions .flow-key")).to_contain_text("only in treated, or at least 3 times the control")
            tab.click(); assert 0 < doc["treated_only"] < len(doc["rows"]), doc["treated_only"]; assert tab.inner_text() == f"Only in treated ({doc['treated_only']})", tab.inner_text(); expect(rows).to_have_count(min(100, doc["treated_only"]))
        step("the table has the column and the tab, and the record has the step", run)
        def demand():
            marks.first.focus(); expect(tip).to_contain_text(re.compile("^acid: ")); pg.keyboard.press("ArrowRight"); expect(tip).to_contain_text(re.compile("^base: ")); expect(tip).to_contain_text(re.compile("control|not found")); pg.keyboard.press("Escape"); expect(tip).to_have_count(0)
            rows.first.get_by_role("button").first.click(); expect(review.locator(".flow-areas th", has_text=re.compile("^Against the control$"))).to_have_count(1); expect(review.locator(".flow-facts dt", has_text=re.compile("^Conditions$"))).to_have_count(0); pg.keyboard.press("Escape"); expect(review.locator(".flow-one")).to_have_count(0)
        step("the ratio to the control is read from the keyboard, and in the page of a compound", demand)
        def sizes():
            for theme in ("light", "dark"):
                pg.evaluate("t => document.documentElement.dataset.theme = t", theme)
                for w, h in ((1440, 900), (1280, 800), (1180, 820), (820, 1180)):
                    pg.set_viewport_size({"width": w, "height": h}); over = pg.evaluate("() => document.documentElement.scrollWidth - innerWidth"); assert over <= 0, (theme, w, over)
                    box = marks.first.bounding_box(); assert box and box["height"] >= 24, box
                    if SHOTS: pg.screenshot(path=f"{SHOTS}/{theme}-{w}.png")
        step("the page fits the desktop and the tablet in both orientations", sizes)
        def saved():
            pg.set_viewport_size({"width": 1280, "height": 800}); review.get_by_role("tab", name=re.compile("^Export")).click()
            with pg.expect_download() as got: review.get_by_role("button", name="Save the comparison of the conditions (CSV)").click()
            assert got.value.suggested_filename.endswith("-cnd.csv") and Path(got.value.path()).read_text() == read(pg, "cnd.csv")
        step("Export has the comparison as a table", saved)
        def command():
            out = tmp / "cli"; lines = ["cnd.conditions=acid=XA_acid_1.mzML,XA_acid_2.mzML,XA_dark_1.mzML;base=XA_base_1.mzML,XA_dark_1.mzML"]
            subprocess.run([*cli_command(), "flow", "batch", *[str(tmp / "in" / n) for n in STUDY], "--set", lines[0], "--out", str(out)], check=True, capture_output=True, cwd=ROOT)
            for f in ("cnd.json", "cnd.csv"): assert read(pg, f) == (out / "g1" / "run" / f).read_text(), f
        step("the command writes the same bytes", command)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
