"""The two switches of the Align step (#7511), with the real engine, on three example files with the roles of the sample table: a rule its files cannot have is off and says why;
the rule of the blank takes rows out of the table, the page says how many and shows them on request, and the CSV holds the rows of the table; a second run starts from the same rule.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_align_rows.py"""
# covers: flow/lazy/flow-button-rows.js, flow/lazy/flow-button-dialog.js, flow/lazy/flow-button-result.js
import os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:1500]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_align_rows_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

RAW = [ROOT / "mzlab" / "web" / "esempi" / f"FullScan-{t}min.mzML" for t in (0, 5, 30)]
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
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce", accept_downloads=True).new_page(); pg.set_default_timeout(120000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(f) for f in RAW])
        pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 3"); pg.locator("#flow-start").click()
        review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); blank = review.get_by_role("checkbox", name="Signals the blank also shows"); qc = review.get_by_role("checkbox", name="Signals that do not repeat")
        times = review.get_by_role("spinbutton", name="Signals the blank also shows")
        def tab(name): review.get_by_role("tab", name=re.compile("^" + name)).click()
        def off():
            review.get_by_label("All signals").check(); expect(start).to_be_enabled(); tab("Align")
            expect(blank).to_be_disabled(); expect(qc).to_be_disabled(); expect(blank).to_have_attribute("title", re.compile("No file is a blank")); expect(times).to_be_disabled()
        step("without a blank and QC files the rules are off and say why", off)
        def on():
            pg.evaluate("SAMPLES.apply([{ file: E.files.find(f => f.file.includes('30min')).file, role: 'blank' }])"); expect(blank).to_be_enabled(); expect(qc).to_be_disabled()
            blank.focus(); pg.keyboard.press("Space"); expect(blank).to_be_checked(); expect(times).to_be_enabled(); expect(times).to_have_value("3"); expect(review.get_by_role("tab", name=re.compile("^Align"))).to_contain_text("1 setting changed")
            times.fill("5"); times.press("Tab"); expect(start).to_be_enabled(); expect(blank).to_be_checked(); expect(times).to_have_value("5")
        step("with a blank the rule turns on from the keyboard and takes its number", on)
        def run():
            start.click(); rows = review.locator(".flow-table tbody tr"); expect(rows.first).to_be_visible(timeout=120000); line = review.locator("p", has_text="The rules of Align leave out")
            left = int(re.search(r"leave out (\d+) signal", line.inner_text())[1]); assert left > 0
            card = lambda name: review.get_by_role("tab", name=re.compile("^" + name)).inner_text()  # noqa: E731
            every = int(re.search(r"(\d+) signal", card("Find"))[1]); assert f"{left} left out" in card("Align"), card("Align")
            tab("Export")
            with pg.expect_download() as d: review.get_by_role("button", name=re.compile("CSV")).first.click()
            assert len(Path(d.value.path()).read_text().strip().splitlines()) - 1 == every - left, "the CSV has not the rows of the table"
            count = lambda: int(re.search(r"\d+", review.get_by_role("button", name=re.compile(r"^All")).first.inner_text())[0])  # noqa: E731
            assert count() == every - left, (count(), every, left)
            line.get_by_role("button", name="Show them too").click(); expect(line.get_by_role("button")).to_have_attribute("aria-pressed", "true"); assert count() == every
        step("the run leaves the rows out of the table and of the CSV, and shows them on request", run)
        def again():
            review.get_by_role("button", name=re.compile("^New run|^Run again|^Back")).first.click(); tab("Align"); expect(blank).to_be_checked(); expect(times).to_have_value("5")
            blank.uncheck(); expect(start).to_be_enabled(); expect(review.get_by_role("tab", name=re.compile("^Align"))).to_contain_text("Automatic")
        step("a new run starts from the same rule, and the rule turns off", again)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
