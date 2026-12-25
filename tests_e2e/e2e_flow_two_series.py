"""Feature table of a run with two series at the same times: the column "Trend" draws one line per series, and the summed areas of a formula (tab "Formula") name their series. Invented values.
Run from the repo root: python3 tests_e2e/e2e_flow_two_series.py"""
# covers: TP_Mine/js/37_feature_table.js, TP_Mine/js/41_tp_table_marks.js, flow/lazy/flow-groups.js
import os, subprocess, sys, tempfile, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402
from lib import open_mzfinder  # noqa: E402
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:700]))

tmp = Path(tempfile.mkdtemp()); site = tmp / "site"
reuse = os.environ.get("MZLAB_PIPE_SITE")
if reuse: site = Path(reuse)
else: subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1).read(); break
    except Exception: __import__("threading").Event().wait(0.1)
errs = []
# the files come in the order of their names, not of their times
MOUNT = """(series) => {
  const at = [["A", 0], ["A", 15], ["A", 5], ["B", 0], ["B", 15], ["B", 5]], areas = [0, 300, 100, 0, 30, 10];
  const session = {
    view: async () => ({ counts: { kept: 1, rows: 1 } }), qc: async () => ({ discarded: [] }),
    rows: async () => [["id"], [1, 301.1, 5.0, 4.9, 5.1, 1, ...areas.flatMap(a => [a, "DETECTED"])]],
    row: async () => ({ rt: 5.0, rt_lo: 4.9, rt_hi: 5.1, cells: [], quality: null, ms2: null }), traces: async () => ({ xic: [], ms1: null, ms2: null }),
  };
  // the start-up notice of a site built without its .wasm files covers the page: hide it, whenever it comes
  const hide = document.createElement("style"); hide.textContent = "#avvio-errore{display:none!important}"; document.head.appendChild(hide);
  document.getElementById("ex-host")?.remove();
  const host = document.createElement("div"); host.id = "ex-host"; host.style.cssText = "position:fixed;inset:0;overflow:auto;background:var(--panel)"; document.body.appendChild(host);
  window.PIPET.mount(host, { session, names: at.map(([s, t]) => s + t), gate: { ok: true, table: true }, say: String, ppm: () => 10, pol: () => 1, formula: "", levels: null, identsOf: () => [], gt: k => k,
    cs: at.map(([s, t]) => ({ series: series ? s : "", time_min: t, kind: t ? "sample" : "t0" })) });
}"""
TREND = "#ex-host #ft-t tbody tr svg"
FORMULA = """async () => {
  await window.TPLAZY.load("flow-groups.js");
  const F = window.FLOW, g = F.formulaGroups({ times: [5, 5], time_series: ["A", "B"], t0_series: ["A", "B"], formula_groups: [{ id: 1, formula: "C7H8N4O2", rows: [1, 2], rt: [5, 6] }],
    rows: [{ id: 1, series: [1000, 0.2], t0_areas: [10, 0] }, { id: 2, series: [500, 0.05], t0_areas: [0, 0] }] })[0];
  const box = document.createElement("div"); F.formulaHooks().extraTabs[0].fill(box, { fdoc: g, fmembers: [] });
  return [...[...box.querySelectorAll("table")].pop().rows].map(r => [...r.cells].map(c => c.textContent).join("|"));
}"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
        pg.wait_for_function("window.PIPET && window.TPRIGA", timeout=60000)
        def trend(series, lines, label):
            pg.evaluate(MOUNT, series); svg = pg.wait_for_selector(TREND, timeout=20000)
            assert svg.get_attribute("aria-label").endswith(label), svg.get_attribute("aria-label")
            assert len(svg.query_selector_all("polyline")) == lines
        step("two series: one line each, in the order of its times", lambda: trend(True, 2, ": A 0, 100, 300; B 0, 10, 30"))
        step("no series in the sample list: one line in the order of the times", lambda: trend(False, 1, ": 0, 0, 100, 10, 300, 30"))
        def formula():
            got = pg.evaluate(FORMULA)
            assert got == ["Time (min)|Series|Area", "0|A|10", "0|B|0", "5|A|1500", "5|B|0.25"], got
        step("each summed area names its series, the time 0 comes first, a small area is not 0", formula)
        step("no page error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
        b.close()
finally:
    srv.terminate()
bad = [s for s in steps if s[1] != "ok"]
for n, r in steps: print(("  ok " if r == "ok" else "  FAIL "), n, "" if r == "ok" else r)
sys.exit(1 if bad else 0)
