"""The experimental Fukui window of Draw (mzlab/web/disegno-fukui.js) on the real `molkit` and `chem` modules: the 3D file of a water molecule gives the atom table with every
hydrogen, the method line and the CSV; a flat record shows the refusal text and no table; changing the phase clears the numbers; Escape closes the dialog.
Run from the repo root: python3 tests_e2e/e2e_disegno_fukui.py"""
# covers: mzlab/web/disegno-fukui.js, mzlab/web/disegno-fukui-map.js, mzlab/web/lang/en/draw-fukui.js
import hashlib, json, os, shutil, socket, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402  (patches wait_for_function for the CSP)
from flock_util import lock_exclusive  # noqa: E402

WATER = "w\n  x\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.1193 O   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000    0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000   -0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0\n  1  3  1  0\nM  END\n"
FLAT = WATER.replace("0.1193", "0.0000").replace("-0.4770", " 0.0000")
SILANE = "s\n  x\n\n  5  4  0  0  0  0  0  0  0  0999 V2000\n" + "".join(f"{x:10.4f}{y:10.4f}{z:10.4f} {e:<3} 0  0  0  0  0  0  0  0  0  0  0  0\n" for e, x, y, z in (
    ("Si", 0, 0, 0), ("H", .8545, .8545, .8545), ("H", -.8545, -.8545, .8545), ("H", -.8545, .8545, -.8545), ("H", .8545, -.8545, -.8545))) + "".join(f"  1  {i}  1  0\n" for i in range(2, 6)) + "M  END\n"
MODS = {"molkit": ("mzlab-mol-wasm", "mzlab_mol_wasm"), "chem": ("mzlab-chem-wasm", "mzlab_chem_wasm")}
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

tmp = Path(tempfile.mkdtemp(prefix="reactivity_worker_"))
feat = tmp / "wasm-feat"; feat.mkdir()
built = ROOT / "site" / "static" / "wasm-feat"
if all((built / k / f"{s}_bg.wasm").exists() for k, (_, s) in MODS.items()):
    for k in MODS: shutil.copytree(built / k, feat / k)
elif not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build the modules"); sys.exit(0)
else:
    with open(os.path.join(tempfile.gettempdir(), "mzlab-build-feat.lock"), "w") as lk:   # shares cargo's target/ with lib.build_feat
        lock_exclusive(lk)
        for k, (crate, stem) in MODS.items():
            subprocess.run(["tools/cargo_wasm.sh", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", crate], cwd=ROOT, check=True, capture_output=True, env=dict(os.environ, MZLAB_WASM_CDYLIB="1"))
            subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(feat / k), f"target/wasm32-unknown-unknown/release/{stem}.wasm"], cwd=ROOT, check=True)

def manifest(wrong=None):
    m = {}
    for k, (_, s) in MODS.items():
        sha = hashlib.sha256((feat / k / f"{s}_bg.wasm").read_bytes()).hexdigest()
        m[k] = {"js": f"{k}/{s}.js", "wasm": f"{k}/{s}_bg.wasm", "sha256": ("0" * 64) if k == wrong else sha}
    return json.dumps(m)
(feat / "manifest.json").write_text(manifest(), encoding="utf-8")
for f in ("reactivity.js", "reactivity-worker.js", "feat-manifesto.js", "disegno-fukui.js", "disegno-fukui-map.js"): shutil.copy(ROOT / "mzlab" / "web" / f, tmp / f)
shutil.copy(ROOT / "mzlab" / "web" / "app-draw.css", tmp / "app-draw.css")
for f in ("draw-fukui.js", "errors-a-m.js"): shutil.copy(ROOT / "mzlab" / "web" / "lang" / "en" / f, tmp / f)
(tmp / "index.html").write_text('<!doctype html><meta charset=utf-8><title>fukui</title><link rel=stylesheet href=app-draw.css><script>const D={};window.I18N={add:(l,o)=>Object.assign(D,o),t:(k,p)=>(D[k]||k).replace(/\\{(\\w+)\\}/g,(m,n)=>p&&n in p?p[n]:m)};</script><script src=draw-fukui.js></script><script src=errors-a-m.js></script><script type=module>import {openFukui} from "./disegno-fukui.js"; window.openFukui = openFukui; window.ready = true;</script>', encoding="utf-8")

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
end = time.time() + 30
while True:
    try:
        socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError:
        if time.time() > end: raise
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_page(viewport={"width": 1024, "height": 768})
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(f"http://127.0.0.1:{PORT}/index.html"); pg.wait_for_function("window.ready === true")
        (tmp / "w.sdf").write_text(WATER, encoding="utf-8"); (tmp / "flat.sdf").write_text(FLAT, encoding="utf-8")
        pg.evaluate("openFukui()")
        def opens():
            assert pg.locator("#fkdlg[open]").count() == 1 and pg.locator("#fk-run").is_disabled()
            assert pg.locator("#fk-out table").count() == 0, "nothing is computed before the user asks"
            assert "experimental" in pg.inner_text("#fk-h").lower()
        step("the window opens empty and Calculate waits for a file", opens)
        def table():
            pg.set_input_files("#fk-file", str(tmp / "w.sdf")); pg.click("#fk-run")
            pg.wait_for_selector("#fk-out table", timeout=120000)
            rows = pg.locator("#fk-out tbody tr").all_inner_texts()
            assert len(rows) == 3 and rows[0].startswith("O1") and rows[1].startswith("H2"), rows
            assert "gas phase" in pg.inner_text("#fk-meta") and "GFN2-xTB" in pg.inner_text("#fk-meta")
            assert "3 atoms" in pg.inner_text("#fk-status")
            assert pg.locator("#fk-csv").is_visible()
        step("a 3D water file gives the atom table with every hydrogen and the method line", table)
        def themap():
            assert pg.locator("#fk-map svg .fk-at").count() == 3 and pg.locator("#fk-map .fk-legend").is_visible()
            before = pg.locator("#fk-map circle").evaluate_all("c => c.map(x => x.getAttribute('fill'))")
            pg.check("#fk-map input[value=f_minus]")
            after = pg.locator("#fk-map circle").evaluate_all("c => c.map(x => x.getAttribute('fill'))")
            assert before != after and pg.locator("#fk-map circle").count() == 3, (before, after)
            pg.focus("#fk-map .fk-at >> nth=0"); assert pg.evaluate("document.activeElement.classList.contains('fk-at')")
        if os.environ.get("FUKUI_SHOT"): pg.locator("#fkdlg").screenshot(path=os.environ["FUKUI_SHOT"])
        step("the map draws every atom, the legend, and f+/f0/f- switch without a new run", themap)
        def csv():
            with pg.expect_download() as d: pg.click("#fk-csv")
            t = Path(d.value.path()).read_text(encoding="utf-8").splitlines()
            assert t[0].startswith("# mzLab fukui-fixed/1; GFN2-xTB") and t[1] == "atom,element,f_plus,f_zero,f_minus" and len(t) == 5, t
            assert abs(sum(float(l.split(",")[4]) for l in t[2:]) - 1) < 1e-3, t
        step("the CSV holds the header, the columns and f- adding to 1", csv)
        def stale():
            pg.check("#fk-water")
            assert pg.locator("#fk-out table").count() == 0 and not pg.locator("#fk-csv").is_visible(), "a changed phase must clear the numbers"
        step("changing the phase clears the shown numbers", stale)
        def silane():
            (tmp / "si.sdf").write_text(SILANE, encoding="utf-8")
            pg.uncheck("#fk-water"); pg.set_input_files("#fk-file", str(tmp / "si.sdf")); pg.click("#fk-run"); pg.wait_for_selector("#fk-out table", timeout=120000)
            rows = pg.locator("#fk-out tbody tr").all_inner_texts()
            assert len(rows) == 5 and rows[0].startswith("Si1"), rows
        step("silicon is shown with its own symbol", silane)
        def colours():
            bars = pg.evaluate("""() => { const c = document.createElement("div"); c.innerHTML = '<table><tr><td class="fk-v fk-pos"><span class="fk-bar"></span></td><td class="fk-v fk-neg"><span class="fk-bar"></span></td></tr></table>';
                document.body.append(c); const r = [...c.querySelectorAll(".fk-bar")].map(x => getComputedStyle(x).backgroundColor); c.remove(); return r; }""")
            ends = pg.evaluate("import('./disegno-fukui-map.js').then(m => [m.mapColor(1, 1), m.mapColor(-1, 1)])")
            assert [x.replace(" ", "") for x in bars] == ends, (bars, ends)
        step("the bars of the table and the map use the same two colours for the same sign", colours)
        def midrun():
            pg.set_input_files("#fk-file", str(tmp / "w.sdf"))
            pg.wait_for_function("!document.querySelector('#fk-run').disabled"); pg.check("#fk-water")
            pg.evaluate("document.querySelector('#fk-run').click()")           # not in the cache: silane next, chosen while water runs
            pg.set_input_files("#fk-file", str(tmp / "si.sdf"))
            pg.wait_for_function("document.querySelector('#fk-cancel').hidden", timeout=120000)
            assert pg.locator("#fk-out table").count() == 0, "numbers of the file before are shown for the new one"
            assert not pg.locator("#fk-run").is_disabled()
        step("another file chosen during a run stops it: its numbers never appear", midrun)
        def fits():
            pg.uncheck("#fk-water"); pg.set_input_files("#fk-file", str(tmp / "w.sdf")); pg.click("#fk-run"); pg.wait_for_selector("#fk-out table", timeout=120000)
            for w, h in ((1440, 900), (1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h})
                assert pg.evaluate("(() => { const d = document.querySelector('#fkdlg'); return d.scrollWidth <= d.clientWidth + 1 && d.getBoundingClientRect().right <= innerWidth; })()"), f"overflow at {w}"
                assert pg.locator("#fk-run").bounding_box()["height"] >= 36
        step("the window fits desktop and tablet widths with the table shown", fits)
        def flat():
            pg.uncheck("#fk-water"); pg.set_input_files("#fk-file", str(tmp / "flat.sdf")); pg.click("#fk-run")
            pg.wait_for_function("document.querySelector('#fk-status').textContent.includes('3D')", timeout=60000)
            assert pg.locator("#fk-out table").count() == 0, "no table for a refused record"
        step("a flat record shows the refusal and no table", flat)
        def keys():
            pg.keyboard.press("Escape")
            assert pg.locator("#fkdlg[open]").count() == 0
        step("Escape closes the dialog", keys)
        b.close()
finally:
    srv.terminate()
    shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
