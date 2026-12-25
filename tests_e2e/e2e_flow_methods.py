"""The methods of a finished run in Export (#7794), with the real engine, on two example files: the table of the parameters with where each value comes from, its filters from the
keyboard, the one value the test changed as "changed by you", and the workbook, which has the bytes of `mzlab-cli flow report --sheet` for the same run; a run that finds products has them and their areas in front, in the run and in its saved result; a result with no record of its run has the button off and says why.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_methods.py"""
# covers: flow/lazy/flow-button-methods.js, flow/lazy/worker-flow-package.js, flow/lazy/flow-button-steps.js, flow/lazy/flow-button-result.js
import os, re, shutil, subprocess, sys, tempfile, threading, urllib.request, zipfile
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from cli_cmd import cli_command

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:1500]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_methods_"))
site = Path(os.environ["MZLAB_PIPE_SITE"]) if "MZLAB_PIPE_SITE" in os.environ else tmp / "site"
if site.parent == tmp:
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
    from lib_sito import add_wasm; add_wasm(site)
    from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

RAW = [ROOT / "mzlab" / "web" / "esempi" / f"HRMS-{t}min.mzML" for t in (0, 10)]
SHEETS = ["Parameters", "Files", "Libraries", "Versions", "Steps", "Levels", "References"]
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
        pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2"); pg.locator("#flow-start").click()
        review = pg.locator("#flow-review"); table = review.locator(".flow-methods"); rows = table.locator("tbody tr:has(td)")
        def saved(name, as_name):
            with pg.expect_download() as d: review.get_by_role("button", name=name, exact=True).click()
            d.value.save_as(tmp / as_name); return tmp / as_name, d.value.suggested_filename
        def shown():
            review.get_by_label("All signals").check(); review.get_by_role("tab", name=re.compile("^Find signals")).click()
            field = review.get_by_role("spinbutton", name="m/z tolerance", exact=True); field.fill("7"); field.press("Tab"); expect(review.get_by_role("tab", name=re.compile("^Find signals"))).to_contain_text("1 setting changed")
            start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled(); start.click()
            expect(review.locator(".flow-table tbody tr").first).to_be_visible(); expect(table).to_have_count(0)      # the engine starts when Export opens
            review.get_by_role("tab", name=re.compile("^Export")).click(); expect(rows.first).to_be_visible()
            assert table.locator("thead th").all_inner_texts() == ["Parameter", "Value", "Default", "Source"]
            assert rows.count() == int(re.search(r"\d+", review.get_by_role("button", name=re.compile("^Every parameter")).inner_text())[0])
            assert table.locator("tbody th[scope=rowgroup]").count() > 3, "a line for each step"
        step("Export shows the parameters of the run, step by step", shown)
        def filtered():
            measured = review.get_by_role("button", name=re.compile("^Measured on the files")); measured.focus(); pg.keyboard.press("Enter"); expect(measured).to_have_attribute("aria-pressed", "true")
            sources = {r.get_attribute("data-source") for r in rows.all()}; assert sources == {"estimated"}, sources
            floor = rows.filter(has_text="Noise floor").filter(has_text=RAW[0].name); expect(floor).to_have_count(1); expect(floor.locator("td").last.locator("small")).not_to_be_empty()
            measured.press("Tab"); expect(table).to_be_focused()
        step("the filter keeps the values measured on the files, each with its file and its proof", filtered)
        def mine():
            yours = review.get_by_role("button", name=re.compile("^Changed by you")); expect(yours).to_contain_text("(3)"); yours.click(); expect(rows).to_have_count(3)      # the one tolerance of the page goes to three steps
            for row in rows.all(): assert row.get_attribute("data-source") == "you" and row.locator("td").nth(1).inner_text() == "7 ppm", row.inner_text()
        step("the filter of the user's own values has the setting that was changed, in each step that takes it", mine)
        def workbook():
            book, name = saved("Save methods (Excel)", "page.xlsx"); assert name == "flow-g1-methods.xlsx", name
            names = re.findall(r'<sheet name="([^"]+)"', zipfile.ZipFile(book).read("xl/workbook.xml").decode()); assert names == SHEETS, names
            result, _ = saved("Save result", "run.flowpkg"); run = tmp / "run"
            subprocess.run([*cli_command(), "flow", "open", str(result), "--out", str(run)], cwd=ROOT, check=True, capture_output=True)
            subprocess.run([*cli_command(), "flow", "report", str(run), "--sheet", str(tmp / "cli.xlsx"), "--samples", str(run / "samples.json")], cwd=ROOT, check=True, capture_output=True)
            assert book.read_bytes() == (tmp / "cli.xlsx").read_bytes(), "the workbook of the page is not the one of the command"
        step("the workbook has seven sheets and the bytes of `flow report --sheet`", workbook)
        def reopened():
            pg.reload(); pg.wait_for_selector("#drop", state="attached"); pg.locator("#flow-start").click()
            with pg.expect_file_chooser() as c: pg.get_by_role("button", name="Open…", exact=True).click()
            c.value.set_files(str(tmp / "run.flowpkg")); review.get_by_role("tab", name=re.compile("^Export")).click(); expect(rows.first).to_be_visible()
            book, name = saved("Save methods (Excel)", "again.xlsx"); assert name == "flow-run-methods.xlsx" and book.read_bytes() == (tmp / "page.xlsx").read_bytes(), name
        step("a saved result opened again, without its raw files, gives the same table and workbook", reopened)
        def found():
            pg.reload(); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(f) for f in RAW])
            pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2"); pg.locator("#flow-start").click()      # the molecule of the example files is the default
            start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled(); start.click(); expect(review.locator(".flow-table tbody tr").first).to_be_visible()
            review.get_by_role("tab", name=re.compile("^Export")).click(); expect(rows.first).to_be_visible()
            book, _ = saved("Save methods (Excel)", "products.xlsx")
            names = re.findall(r'<sheet name="([^"]+)"', zipfile.ZipFile(book).read("xl/workbook.xml").decode()); assert names == ["Products", "Kinetics (areas)", *SHEETS], names
            result, _ = saved("Save result", "products.flowpkg"); run = tmp / "products"
            subprocess.run([*cli_command(), "flow", "open", str(result), "--out", str(run)], cwd=ROOT, check=True, capture_output=True)
            subprocess.run([*cli_command(), "flow", "report", str(run), "--sheet", str(tmp / "cli2.xlsx"), "--samples", str(run / "samples.json")], cwd=ROOT, check=True, capture_output=True)
            assert book.read_bytes() == (tmp / "cli2.xlsx").read_bytes(), "the workbook of the page is not the one of the command"
            pg.reload(); pg.wait_for_selector("#drop", state="attached"); pg.locator("#flow-start").click()
            with pg.expect_file_chooser() as c: pg.get_by_role("button", name="Open…", exact=True).click()
            c.value.set_files(str(result)); review.get_by_role("tab", name=re.compile("^Export")).click(); expect(rows.first).to_be_visible()
            assert saved("Save methods (Excel)", "again2.xlsx")[0].read_bytes() == book.read_bytes()
        step("a run that finds products has them and their areas in front, with the bytes of the command, and so has its saved result", found)
        def off():
            pg.evaluate("""() => { const box = document.createElement("div"); box.id = "no-record"; document.querySelector("#flow-review").append(box);
              QTOOLS.guided.methods.mount(box, box, FLOW, { record: {} }, { label: "", name: "x.xlsx" })(); }""")
            save = pg.locator("#no-record button"); expect(save).to_be_disabled(); expect(save).to_have_attribute("title", "This result has no record of its run.")
        step("without the record of the run the button is off and says why", off)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait(); shutil.rmtree(tmp, ignore_errors=True)
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
