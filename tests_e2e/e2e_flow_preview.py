"""Flow, the Preview box (flow/lazy/flow-button-degradation.js): on invented Orbitrap-like files (two times, three replicates each, one replicate with ions of its own),
`U.preview` fills a host box with the parent curve (the total signal per file when there is no parent) and the map of new and gone signals, each when the engine .wasm answers; the map selector, the tooltip
(time and m/z) and the arrow keys read the signals one by one; a second call replaces the first. Builds the site and the engine .wasm. Every number is invented.
Run from the repo root: python3 tests_e2e/e2e_flow_preview.py"""
# covers: flow/lazy/flow-button-degradation.js
import shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, Steps
if not ((ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js").exists() or (shutil.which("cargo") and shutil.which("wasm-bindgen"))):
    print("SKIP the engine .wasm is not built (site/static/wasm) and cargo or wasm-bindgen is missing"); sys.exit(0)
import numpy as np
import dati_sintetici as d

PARENT, PRODUCT = 301.1234, 417.2222
PORT = free_port(); step = Steps()


def features(parent, product, extra=0.0):
    """Forty ions in every file, the parent, a product that appears and, in a file that differs, ions of its own."""
    base = [(150.0 + 17.31 * i, 1.0 + (i % 9) * 0.9, 0.08, 3.0e5 + (i % 5) * 2.0e5) for i in range(40)]
    return base + [(PARENT, 6.0, 0.08, parent), (PRODUCT, 7.5, 0.08, product)] + [(500.0 + 9.13 * i, 1.0 + (i % 9), 0.08, extra) for i in range(30)]


tmp = Path(tempfile.mkdtemp(prefix="flow_preview_")); site = tmp / "site"; files = tmp / "files"; files.mkdir()
SPEC = {"x-0min-1": features(4.0e6, 0), "x-0min-2": features(4.0e6, 0), "x-0min-3": features(4.0e6, 0),
        "x-30min-1": features(1.0e6, 3.0e6), "x-30min-2": features(1.0e6, 3.0e6), "x-30min-3": features(1.0e6, 3.0e6, 2.0e6)}
for i, (name, f) in enumerate(SPEC.items()):
    d.hr_series(files / f"{name}.mzML", np.random.default_rng(10 + i), f, rt_end=10.0)
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
errs = []
NAMES = [f"{n}.mzML" for n in SPEC]
RUN = """async (arg) => {
  const [names, mz] = arg;
  await TPLAZY.load("flow-button.js", "flow-button-degradation.js");
  document.querySelectorAll("#pvhost").forEach(n => n.remove());
  const host = document.createElement("div"); host.id = "pvhost"; host.style.cssText = "position:fixed;inset:20px;overflow:auto;background:#fff;z-index:99999;padding:16px";
  const body = document.createElement("div"); host.append(body); document.body.append(host);
  const t = n => +n.match(/-(\\d+)min/)[1];
  const doc = {groups: [{files: names.map(n => ({file: n, role: t(n) === 0 ? "t0" : "sample"})), tp: {expected_mz: mz}}]};
  const plans = [{samples: {samples: names.map(n => ({file: n, time_min: t(n)}))}}];
  const shown = await QTOOLS.guided.preview(body, {files: names.map(n => ({name: n, resolution: "hr"})), doc, plans});
  for (let i = 0; i < 300 && body.querySelector(".flow-pv")?.hasAttribute("aria-busy"); i++) await new Promise(r => setTimeout(r, 100));
  return shown;
}"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
        pg.set_default_timeout(120000)
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [str(files / n) for n in NAMES])
        wait_for_js(pg, f"(E.files || []).filter(f => !f._pre && !f.gone).length >= {len(NAMES)}")
        BOX = "#pvhost .flow-pv"

        def two_panels():
            assert pg.evaluate(RUN, [NAMES, PARENT]) is True
            t = pg.inner_text(BOX)
            assert "Parent peak height" in t and "New" in t and "Gone" in t, t
            assert "Total signal per file" not in t and pg.locator(BOX + " .flow-pv-rows").count() == 0, t
            assert pg.locator(BOX + "[aria-busy]").count() == 0
            assert "Preview" not in t   # the title is the page's: the box adds no words of caution
        step("with a parent: the curve and the map, no total signal bars", two_panels)

        def replicates():
            assert "30 min R3 differs" in pg.inner_text(BOX + " .flow-pv-parent")
        step("the replicate with ions of its own is named under the curve", replicates)

        def map_reads():
            pick = pg.locator(BOX + " select")
            assert pick.count() == 1 and "30 min vs 0 min" in pick.inner_text(), pick.inner_text()
            svg = pg.locator(BOX + " .flow-pv-map svg")
            svg.focus(); pg.keyboard.press("ArrowRight")
            tip = pg.locator(BOX + " .flow-pv-tip")
            wait_for_js(pg, "(() => { const t = document.querySelector('.flow-pv-tip'); return t && /RT [0-9.]+ min, m\\/z [0-9.]+/.test(t.textContent); })()")
            assert "m/z" in tip.inner_text()
            pg.keyboard.press("Escape")
            wait_for_js(pg, "(() => { const t = document.querySelector('.flow-pv-tip'); return !t || t.hidden || !t.textContent; })()")
        step("the map reads the signals with the arrow keys: RT and m/z in the tooltip, Escape closes it", map_reads)

        def second_call():
            assert pg.evaluate(RUN, [NAMES[:2] + NAMES[3:5], PARENT]) is True
            assert pg.locator("#pvhost .flow-pv").count() == 1 and pg.locator(BOX + " .flow-pv-rows").count() == 0
        step("a new call replaces the box", second_call)

        def no_parent():
            for mz in (None, 999.9999):   # no molecule, and a molecule that no file holds
                assert pg.evaluate(RUN, [NAMES, mz]) is True
                t = pg.inner_text(BOX)
                assert "Total signal per file" in t and "Parent peak height" not in t, t
                assert "3 replicates per time" in t and "30 min R3 differs" in t, t
                assert pg.locator(BOX + " .flow-pv-rows > div").count() == len(NAMES)
        step("without a parent the total signal per file takes the place of the curve", no_parent)

        def close_times():
            assert pg.evaluate("""async ([names, mz]) => {
              const doc = {groups: [{files: names.map(n => ({file: n, role: "sample"})), tp: {expected_mz: mz}}]};
              const times = [0, 5, 7, 120], plans = [{samples: {samples: names.map((n, i) => ({file: n, time_min: times[i]}))}}];
              const body = document.querySelector("#pvhost > div");
              await QTOOLS.guided.preview(body, {files: names.map(n => ({name: n, resolution: "hr"})), doc, plans});
              for (let i = 0; i < 300 && body.querySelector(".flow-pv").hasAttribute("aria-busy"); i++) await new Promise(r => setTimeout(r, 100));
              const boxes = [...body.querySelectorAll(".flow-pv-parent svg text")].filter(t => !t.textContent.endsWith("%")).map(t => t.getBoundingClientRect());
              return {n: boxes.length, hit: boxes.some((a, i) => boxes.slice(i + 1).some(b => a.left < b.right && b.left < a.right && a.top < b.bottom - 1 && b.top < a.bottom - 1))};
            }""", [NAMES[:4], PARENT]) == {"n": 4, "hit": False}
        step("times that are close on the axis do not overlap", close_times)

        def same_again():
            assert pg.evaluate("""async ([names, mz]) => {
              const doc = {groups: [{files: names.map(n => ({file: n, role: "sample"})), tp: {expected_mz: mz}}]};
              const plans = [{samples: {samples: names.map(n => ({file: n, time_min: +n.match(/-(\\d+)min/)[1]}))}}];
              const body = document.querySelector("#pvhost > div"), what = {files: names.map(n => ({name: n, resolution: "hr"})), doc, plans};
              await QTOOLS.guided.preview(body, what);
              await QTOOLS.guided.preview(body, what);   // the page checks the plan again while the pieces are still coming
              for (let i = 0; i < 300 && body.querySelector(".flow-pv").hasAttribute("aria-busy"); i++) await new Promise(r => setTimeout(r, 100));
              return !body.querySelector(".flow-pv").hasAttribute("aria-busy") && !!body.querySelector(".flow-pv-map svg") && !body.querySelector(".flow-pv-wait");
            }""", [NAMES, 301.1]) is True
        step("a second call with the same data leaves the run in progress alone", same_again)

        def one_time():
            assert pg.evaluate(RUN, [NAMES[:3], PARENT]) is False   # a single time has nothing to compare: the page keeps its box hidden
            assert pg.locator("#pvhost .flow-pv").count() == 0
        step("files of a single time give no box", one_time)
        b.close()
finally:
    srv.kill(); shutil.rmtree(tmp, ignore_errors=True)
assert not errs, errs
for n, r in step: print(r if r == "ok" else "FAIL", n, "" if r == "ok" else r)
sys.exit(any(s != "ok" for _, s in step))
