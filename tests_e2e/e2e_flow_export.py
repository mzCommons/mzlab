"""The Export step of the results (#7521), with the real engine: one list, each file with what it is for; the table comes before the identifications, which are there only when a library, a list or
the formulas say something of the rows; the methods text of the page is the one of `flow report --methods` on the same run. The list of suspects is invented.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_export.py"""
# covers: flow/lazy/flow-button-export.js, flow/lazy/flow-button-result.js, flow/lazy/flow-web-batch.js, mzlab/web/app-phone.css
import os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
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

tmp = Path(tempfile.mkdtemp(prefix="flow_export_"))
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
        pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page(); pg.set_default_timeout(120000)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(DEMO / n) for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")])
        pg.wait_for_function("typeof E !== 'undefined' && E.files && E.files.length >= 2"); pg.locator("#flow-start").click()
        review = pg.locator("#flow-review"); review.get_by_label("All signals").check(); start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled()
        tab = lambda name: review.get_by_role("tab", name=re.compile("^" + name)); lines = review.locator(".flow-saves > li"); names = "Save the identifications (CSV)"
        read = lambda name: pg.evaluate("n => FLOW.batch.read('g1/run/' + n).then(t => typeof t === 'string' ? t : new TextDecoder().decode(t))", name)
        def saved(label):
            with pg.expect_download() as d: review.get_by_role("button", name=label, exact=True).click()
            return d.value.suggested_filename, Path(d.value.path()).read_bytes()
        def run():
            start.click(); expect(review.locator(".flow-table tbody tr").first).to_be_visible(timeout=120000); tab("Export").click(); expect(lines.first).to_be_visible()
        def plain():
            run(); expect(review.get_by_role("button", name=names)).to_have_count(0)
            assert lines.count() == lines.locator("small").count() == lines.locator("button").count(), "a file without what it is for"
        step("each file has what it is for; without a library, a list or formulas there are no identifications", plain)
        def listed():
            review.get_by_role("button", name=re.compile("^New run")).first.click(); tab("Identify").click(); csv = tmp / "list.csv"; csv.write_text("name,inchikey,formula,mass\nAlpha,AAAAAAAAAAAAAA-AAAAAAAAAA-N,CH4O,1999.9\n", encoding="utf-8")
            review.get_by_label("Lists to search by mass").set_input_files(str(csv)); expect(tab("Identify")).to_contain_text("suspects"); expect(start).to_be_enabled(); run(); said = lines.locator("button").all_inner_texts()
            assert said[:4] == ["Save result", "Save the table (CSV)", names, "Save the methods text"], said
            assert saved(names)[1].decode() == read("ann.csv")
        step("with a list the identifications follow the table", listed)
        def methods():
            name, text = saved("Save the methods text"); assert name == "g1-methods.md"; report = tmp / "report.json"; report.write_text(read("report.json"), encoding="utf-8", newline="")
            done = subprocess.run([*cli_command(), "flow", "report", str(report), "--methods"], cwd=ROOT, capture_output=True); assert done.returncode == 0, done.stderr[-900:]
            assert done.stdout.strip() == text.strip(), "another text than the CLI"; assert b" was run with " not in text, "a step of the plan has no sentence of its own"
        step("the methods text is the one of the CLI, and every step has its sentence", methods)
        def small():
            for width in (768, 390):
                pg.set_viewport_size({"width": width, "height": 844}); expect(lines.first).to_be_visible(); assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth"), width
        step("the list fits a tablet and a phone", small)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
