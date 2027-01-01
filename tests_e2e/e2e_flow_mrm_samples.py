"""The Flow of a vendor MRM file on the built site (synthetic files, no laboratory data): every sample of tools/wiff_metodo_condiviso.py (three samples) reaches the
results, and the one sample of tools/wiff_dad_mrm.py, that a plan names by its .wiff and Data by its mzML, gives its table (#10916). The table of `features.mrm` records the dataset of the sample list, not the mzML written for the run: it once recorded the latter, and the page left
the samples out one after the other (#10874). Builds the site and the .wasm of mzFinder (needs cargo and wasm-bindgen: SKIP without). Run from the repo root:
python3 tests_e2e/e2e_flow_mrm_samples.py"""
import os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
# covers: flow/lazy/flow-web-transitions.js, crates/mzlab-feat-wasm/src/run_mrm.rs

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build the .wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_mrm_samples_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
data = tmp / "w"; data.mkdir()
for maker in ("wiff_metodo_condiviso.py", "wiff_dad_mrm.py"): subprocess.run([sys.executable, str(ROOT / "tools" / maker), str(data)], check=True, capture_output=True)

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
        def flow(stem, samples):
            """The results of the Flow of `stem`.wiff as the page words them, after pressing Start."""
            pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.tour.flow',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.QTOOLS", timeout=120000)
            pg.set_input_files("#pick", [str(data / f"{stem}.wiff"), str(data / f"{stem}.wiff.scan")])
            lib.wait_for_js(pg, f"E.files.length >= {samples} && E.pending.length === 0 && UPBUSY === 0", timeout=120000)
            pg.click('#nav button[data-v="flow"]')
            back = pg.get_by_role("button", name="Back to Flow")
            back.or_(pg.get_by_role("button", name="Start", exact=True)).first.wait_for(timeout=120000)
            if back.is_visible(): back.click()
            pg.get_by_role("button", name="Start", exact=True).click(timeout=120000)
            lib.wait_for_js(pg, "/to save/.test(document.body.innerText)", timeout=120000)
            text = pg.evaluate("document.body.innerText"); pg.context.close()
            return text
        def every_sample():
            text = flow("metodocond", 3)
            assert "File omitted" not in text and "failed" not in text, text[:900]
            assert "3 files" in text, text[:900]
        def one_sample():
            text = flow("dadmrm", 1)
            assert "not available" not in text and "failed" not in text, text[:900]
            assert "1 file" in text and "0 peaks" not in text, text[:900]
        step("the Flow of a three-sample .wiff keeps the three samples", every_sample)
        step("the Flow of a one-sample .wiff gives its table", one_sample)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
