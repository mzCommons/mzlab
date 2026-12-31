"""Flow, the view of a removal/1 (table.removal; flow/lazy/flow-views-removal.js), with an invented document: one line per feature and file, the files left out with their reason, sorting by a
removal with missing values last, the two files a percentage compares opened with the keyboard; no axe violation.
Builds the site (no .wasm: the view is JS only). Run from the repo root: python3 tests_e2e/e2e_flow_removal_view.py"""
# covers: flow/lazy/flow-views-removal.js, flow/lazy/flow-sortable.js, flow/lazy/flow-report.js, mzlab/web/lang/en/flow-conditions.js
import json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, Steps
PORT = free_port(); step = steps = Steps(); errs = []


def obs(file, phase, area, light=None):
    r = None if light is None else dict(baseline="a.mzML", endpoint=file, percent=light)
    return dict(file=file, reactor="R1", phase=phase, adsorption_min=30, irradiation_min=None if phase == "adsorbed" else 10, area=area, reconstructed=False,
                apparent_adsorption=None, light_removal=r, total_removal=r)


DOC = json.dumps(dict(schema="removal/1", table="t.csv", table_sha256="a" * 64, samples_sha256="b" * 64, quantity="area",
                      excluded=[dict(file="extra.mzML", reason="not_in_samples")], choices=[dict(key="basis", value="relative_signal", reason="areas")],
                      rows=[dict(id="1", mz=100.5, rt_min=1.5, observations=[obs("a.mzML", "adsorbed", 100), obs("b.mzML", "light", 40, 60.0)]),
                            dict(id="2", mz=200.5, rt_min=2.5, observations=[obs("a.mzML", "adsorbed", 100), obs("b.mzML", "light", 80, 20.0)])]))
tmp = Path(tempfile.mkdtemp(prefix="flow_rem_view_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
AXE = lib.axe_path()
ROWS = "() => [...document.querySelectorAll('.flx-res [data-removal=rows] > table > tbody > tr')].map(r => r.dataset.id)"

try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1280, "height": 800}).new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=60000); pg.click('#nav button[data-v="flow"]'); pg.wait_for_selector("#flx-root", timeout=30000)
        wait_for_js(pg, "window.FLOW && FLOW.openRemoval && FLOW.VIEWS && FLOW.VIEWS.some(v => v.id === 'corsa')")

        def shown():
            pg.evaluate("async text => { await FLOW.openResult({ type: 'report', label: 'removal.json', text: async () => text }); }", DOC)
            pg.wait_for_selector(".flx-res [data-removal=rows]", timeout=20000)
            assert pg.evaluate(ROWS) == ["1", "1", "2", "2"]
            assert "not a concentration" in pg.locator("[data-removal=limit]").inner_text()
            pg.click("[data-removal=left] summary")
            assert pg.locator("[data-removal=left] li").all_inner_texts() == ["extra.mzML: no row in the samples file"]
        step("one line per feature and file, the files left out with their reason", shown)

        def sorting():
            pg.click("button[data-sort=lit]")
            assert pg.evaluate(ROWS) == ["2", "1", "1", "2"], pg.evaluate(ROWS)
            pg.click("button[data-sort=lit]")
            assert pg.evaluate(ROWS) == ["1", "2", "1", "2"], pg.evaluate(ROWS)
        step("sorting by light removal: the lines without a value stay last", sorting)

        def between():
            box = pg.locator("[data-removal=rows] summary").first; box.focus(); box.press("Enter")
            assert "from a.mzML to b.mzML" in pg.locator("[data-removal=rows] details[open]").first.inner_text()
            assert box.bounding_box()["height"] >= 24
        step("the two files of a percentage open with the keyboard", between)

        def axe():
            if not AXE: return
            pg.add_script_tag(path=AXE)
            found = pg.evaluate("async () => (await axe.run(document.querySelector('.flx-res'))).violations.map(v => v.id)")
            assert not found, found
        step("no axe violation", axe)
        pg.screenshot(path="/tmp/removal.png")
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
