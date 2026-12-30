""""Combine analyses" on the Flow page (flow/lazy/flow-button-study.js): the sheet it writes, the join and the correlations are the bytes of `mzlab-cli study`. Invented tables.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_study.py"""
# covers: flow/lazy/flow-button-study.js, mzlab/web/tpmine-loader.js, mzlab/web/lang/en/flow-import.js
import os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from cli_cmd import cli_command

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_study_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

DATA = ROOT / "tests" / "data" / "study"
TABLES, SHEET = [DATA / "metabolites.csv", DATA / "proteins.tsv"], DATA / "samples.csv"

def cli(*args):
    o = subprocess.run([*cli_command(), "study", *map(str, args)], cwd=ROOT, capture_output=True); assert o.returncode == 0, o.stderr[-900:]; return o.stdout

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
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.locator("#flow-start").click()
        d = pg.locator("#flow-study")

        def saved(name):
            with pg.expect_download() as got: d.get_by_role("button", name=name).click()
            to = tmp / got.value.suggested_filename; got.value.save_as(to); return to.read_bytes()

        def sheet():
            pg.get_by_role("button", name="Combine analyses…").click()
            expect(d).to_be_visible(); expect(d.get_by_role("button", name="Combine", exact=True)).to_be_disabled()
            d.get_by_label("Tables (CSV, TSV)").set_input_files([str(f) for f in TABLES])
            assert saved("Download the sample sheet") == cli("sheet", *TABLES)
        step("the dialog writes the sample sheet of the chosen tables", sheet)

        def combined():
            d.get_by_label("Filled sample sheet").set_input_files(str(SHEET))
            d.get_by_role("button", name="Combine", exact=True).press("Enter")
            expect(d).to_contain_text("24 samples, 23 in every table."); expect(d).to_contain_text("1 of 25 feature pairs")
            expect(d).to_contain_text("m_planted"); expect(d).to_contain_text("Not validated")
            assert saved("Save the joined values (CSV)") == cli("join", *TABLES, "--samples", SHEET)
            assert saved("Save the pairs (CSV)") == cli("links", *TABLES, "--samples", SHEET)
        step("the join and the correlations are the bytes of the command line", combined)

        def narrow():
            pg.set_viewport_size({"width": 768, "height": 1024})
            assert d.evaluate("e => e.scrollWidth <= e.clientWidth + 1"), "the dialog scrolls sideways"
            pg.screenshot(path=str(tmp / "study-768.png"))
            pg.set_viewport_size({"width": 1280, "height": 800}); pg.screenshot(path=str(tmp / "study-1280.png"))
            pg.keyboard.press("Escape"); expect(d).to_have_count(0); expect(pg.locator("#flow-study-open")).to_be_focused()
        step("tablet width, and Escape gives the focus back", narrow)
        b.close()
finally:
    srv.terminate()
for s in steps: print(s)
print("page errors:", errs, "screenshots:", tmp)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
