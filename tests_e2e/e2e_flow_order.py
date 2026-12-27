"""The products in the results of Flow open by score, best first, with a Score column (flow/lazy/flow-button-order.js), with the real engine: the molecule stays on top, the scores go down, a click on
the head of the column goes back to the order of the network and a second click to the score. The table fits the desktop and the tablet in both orientations.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_order.py"""
# covers: flow/lazy/flow-button-order.js, flow/lazy/flow-button-result.js, flow/lazy/flow-button-rows.js
import os, shutil, subprocess, sys, tempfile, threading, urllib.request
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

tmp = Path(tempfile.mkdtemp(prefix="flow_order_"))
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
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(e){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        names = ["HRMS-0min.mzML", "HRMS-10min.mzML"]
        pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); pg.set_input_files("#pick", [str(DEMO / n) for n in names])
        pg.wait_for_function(f"typeof E !== 'undefined' && E.files && E.files.length >= {len(names)}"); pg.locator("#flow-start").click()
        review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); expect(start).to_be_enabled(); start.click()
        head = review.locator(".flow-table thead th", has_text="Score"); expect(head).to_be_visible()
        scores = lambda: [c.inner_text() for c in review.locator(".flow-table tbody tr td:last-child").all()]
        names_ = lambda: [r.locator("td").first.inner_text() for r in review.locator(".flow-table tbody tr").all()]
        def by_score():
            got = scores(); assert got[0] == "\u2014", got      # the molecule has no score and stays on top
            nums = [float(x) for x in got[1:] if x != "\u2014"]; assert len(nums) >= 2 and nums == sorted(nums, reverse=True), got
            expect(head).to_have_attribute("aria-sort", "descending")
        step("opens by score, the molecule first", by_score)
        def network():
            first = names_(); head.get_by_role("button").click(); expect(head).to_have_attribute("aria-sort", "none")
            assert names_()[0] == first[0] and sorted(names_()) == sorted(first)
            head.get_by_role("button").click(); expect(head).to_have_attribute("aria-sort", "descending"); assert names_() == first
        step("the head goes to the order of the network and back", network)
        def sizes():
            for w, h in ((1280, 800), (1440, 900), (820, 1180), (1180, 820)):
                pg.set_viewport_size({"width": w, "height": h})
                pg.wait_for_function("() => document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.flow-table')].filter(t => t.offsetParent).every(t => t.scrollWidth <= t.clientWidth + 1)")
        step("the table fits the four sizes", sizes)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait()
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
