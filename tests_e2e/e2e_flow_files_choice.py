"""What the user chooses for the files in the Files step of Flow (#8495), with the real engine: a file left out stays out of the run of Advanced too, one opened later goes in.
The files are the example runs under invented names.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_files_choice.py"""
# covers: flow/lazy/flow-button-canvas.js, flow/lazy/flow-fix.js, flow/lazy/flow-live.js
import os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib
lib.AUTO_TIMES = False      # the raw proposals

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, f"FAIL {' '.join(str(e).split()) or repr(e)}"[:1500]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_files_choice_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

NAMES = ["C0_Lamp.mzML", "C2_Lamp.mzML", "C5_Lamp.mzML"]
for k, name in enumerate(NAMES):      # a byte more in each, or the page takes them for copies
    (tmp / name).write_bytes((ROOT / "mzlab" / "web" / "esempi" / ("HRMS-10min.mzML" if k else "HRMS-0min.mzML")).read_bytes() + b"\n" * k)
A, B, C = NAMES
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
        def page(names):
            """A browser with a storage of its own, on the Flow page, with these files open and their list open."""
            pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page(); pg.set_default_timeout(60000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); add(pg, names)
            pg.locator("#flow-start").click(); pg.locator(".flow-files summary").first.click()
            return pg
        def add(pg, names): pg.set_input_files("#pick", [str(tmp / n) for n in names]); lib.loaded(pg)

        def canvas():
            pg = page([A, B]); review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); card = pg.locator('.fln[data-key="import"]')
            runs = lambda name: pg.wait_for_function("n => window.FLOW?.live?.modeOf(n)", arg=name)
            review.get_by_role("checkbox", name=B, exact=True).uncheck(); expect(pg.locator("#flow-step-files")).to_contain_text("1 file"); expect(start).to_be_enabled()
            pg.locator("#flow-advanced").click(); expect(card).to_contain_text("1 of 2 files"); runs(A)
            assert pg.evaluate("n => FLOW.live.modeOf(n)", B) == "", "the run of Advanced reads the file left out"
            add(pg, [C]); pg.evaluate("FLOW.live.change()"); runs(C)      # opened from the canvas
            assert pg.evaluate("n => FLOW.live.modeOf(n)", B) == "", "the file left out came back with the new one"
            pg.context.close()
        step("a file left out in Files is not in the run of Advanced; one opened later is", canvas)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait(); shutil.rmtree(tmp, ignore_errors=True)
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
