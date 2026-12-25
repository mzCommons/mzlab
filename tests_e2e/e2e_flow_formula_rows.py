"""Feature table view, the formula groups of tp_table (TP_Mine/js/37_feature_table.js `fgroups`, flow/lazy/flow-groups.js `formulaHooks`): the table is mounted with a stub session and the groups of `formula_groups`
(tptab/1). From the start the chip «One row per formula» is on: the peaks of one formula are one row (the tallest peak) whose RT cell lists all their times; off, every peak is a row again, and the export
keeps one row per peak either way. Without groups there is no chip and the table is the one it was.
Run from the repo root: python3 tests_e2e/e2e_flow_formula_rows.py"""
# covers: TP_Mine/js/37_feature_table.js, TP_Mine/js/42_tp_table.js, flow/lazy/flow-groups.js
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
STUB = """(withGroups) => {
  const session = {
    view: async () => ({ counts: { kept: 4, rows: 4 } }), qc: async () => ({ discarded: [] }),
    rows: async () => [["id"], [1, 301.1, 5.0, 4.9, 5.1, 1, 1000, "DETECTED"], [2, 301.1, 6.0, 5.9, 6.1, 1, 3000, "DETECTED"], [3, 301.1, 7.0, 6.9, 7.1, 1, 500, "DETECTED"], [4, 405.2, 8.0, 7.9, 8.1, 1, 800, "DETECTED"]],
    row: async () => ({ rt: 5.0, rt_lo: 4.9, rt_hi: 5.1, cells: [{ type: "sample", state: "detected", area: 1000, time: 0, apex_rt: 5.0 }], quality: null, ms2: null }),
    traces: async () => ({ xic: [], ms1: null, ms2: null }),
  };
  // the start-up notice of a site built without its .wasm files covers the page: hide it, whenever it comes
  const hide = document.createElement("style"); hide.textContent = "#avvio-errore{display:none!important}"; document.head.appendChild(hide);
  const host = document.createElement("div"); host.id = "ex-host"; host.style.cssText = "position:fixed;left:0;top:0;width:100%;max-width:900px;height:100%;overflow:auto;background:var(--panel)"; document.body.appendChild(host);
  const T = { "flow.fgrp.chip": "One row per formula", "flow.fgrp.chip.title": "One row for the peaks of a formula", "flow.fgrp.count": "{n} formula groups ({m} peaks)" };
  const o = { session, names: ["a"], gate: { ok: true, table: true }, say: e => String(e && e.message || e), cs: null, ppm: () => 10, pol: () => 1, formula: "", levels: null, identsOf: () => [],
    gt: (k, q) => String(T[k] || k).replace(/\\{(\\w+)\\}/g, (_, v) => q[v]) };
  if (withGroups) o.fgroups = [{ id: 1, formula: "C7H8N4O2", rows: [1, 2, 3], rt: [5, 6, 7], series: [0, 4500], times: [0, 30], max_area: 3000, tmax: 30 }];
  if (withGroups === "series") {   // two series at 0, 5 and 15 min, the files in the order of their names
    const at = [["A", 0], ["A", 15], ["A", 5], ["B", 0], ["B", 15], ["B", 5]];
    delete o.fgroups; o.names = at.map(([s, t]) => s + t); o.cs = at.map(([series, t]) => ({ series, time_min: t, kind: t ? "sample" : "t0" }));
    session.rows = async () => [["id"], [1, 301.1, 5.0, 4.9, 5.1, 1, ...[0, 300, 100, 0, 30, 10].flatMap(a => [a, "DETECTED"])]];
  }
  window.__mounted = window.PIPET.mount(host, o);
}"""
ROWS = "[...document.querySelectorAll('#ex-host #ft-t tbody tr')].map(tr => tr.textContent.replace(/\\s+/g, ' ').trim())"
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def fresh(groups):
            c = b.new_context(viewport={"width": 1100, "height": 900}, reduced_motion="reduce", accept_downloads=True); pg = c.new_page()
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/"); open_mzfinder(pg)
            pg.wait_for_function("window.PIPET && window.TPRIGA", timeout=60000)
            pg.evaluate(STUB, groups); pg.wait_for_selector("#ex-host #ft-t tbody tr", timeout=20000)
            return pg
        pg = fresh(False)
        def plain():
            assert pg.query_selector('#ex-host [data-fc="fgrp"]') is None
            assert len(pg.evaluate(ROWS)) == 4
        step("without formula groups there is no chip and every peak is a row", plain)
        pg.context.close()
        pg = fresh(True)
        def start():
            chip = pg.query_selector('#ex-host [data-fc="fgrp"]'); assert chip and chip.get_attribute("aria-pressed") == "true"
            lib.wait_for_js(pg, ROWS + ".length === 2")
            rows = pg.evaluate(ROWS)
            assert "5.00, 6.00, 7.00" in rows[0] and "8.00" in rows[1], rows
            assert "1 formula groups (3 peaks)" in pg.inner_text("#ex-host #ft-n"), pg.inner_text("#ex-host #ft-n")
            assert pg.evaluate("window.FEATMAP.rows().map(r => r.id)") == [2, 4]
        step("from the start one row stands for the peaks of a formula, with all their times", start)
        def off():
            pg.click('#ex-host [data-fc="fgrp"]'); lib.wait_for_js(pg, ROWS + ".length === 4")
            assert pg.query_selector('#ex-host [data-fc="fgrp"]').get_attribute("aria-pressed") == "false"
            assert "5.00, 6.00" not in " ".join(pg.evaluate(ROWS))
        step("off, every peak is a row again", off)
        def on():
            pg.click('#ex-host [data-fc="fgrp"]'); lib.wait_for_js(pg, ROWS + ".length === 2")
        step("on again, one row per formula", on)
        def export():
            pg.click("#ex-host .tpt-xm summary")
            with pg.expect_download() as d: pg.click('#ex-host [data-x="csv"]')
            text = Path(d.value.path()).read_text(encoding="utf-8-sig")
            lines = [l for l in text.splitlines() if l and not l.startswith("#")]
            assert len(lines) == 1 + 4, lines
        step("the export keeps one row per peak while the view shows one per formula", export)
        def series():
            # two series at the same times: each line names its own, the time 0 comes first, a small area is not 0
            got = pg.evaluate("""async () => {
              await window.TPLAZY.load("flow-groups.js");
              const F = window.FLOW, g = F.formulaGroups({ times: [5, 5], time_series: ["A", "B"], t0_series: ["A", "B"], formula_groups: [{ id: 1, formula: "C7H8N4O2", rows: [1, 2], rt: [5, 6] }],
                rows: [{ id: 1, series: [1000, 0.2], t0_areas: [10, 0] }, { id: 2, series: [500, 0.05], t0_areas: [0, 0] }] })[0];
              const box = document.createElement("div"); F.formulaHooks().extraTabs[0].fill(box, { fdoc: g, fmembers: [] });
              return [...[...box.querySelectorAll("table")].pop().rows].map(r => [...r.cells].map(c => c.textContent).join("|"));
            }""")
            assert got == ["Time (min)|Series|Area", "0|A|10", "0|B|0", "5|A|1500", "5|B|0.25"], got
        step("with two series each summed area names its series", series)
        pg.context.close()
        pg = fresh("series")
        def trend():
            # one line per series, each in the order of its times: one line for all would go up and down between the two
            svg = pg.query_selector("#ex-host #ft-t tbody tr svg"); assert svg, pg.evaluate(ROWS)
            assert svg.get_attribute("aria-label").endswith(": A 0, 100, 300; B 0, 10, 30"), svg.get_attribute("aria-label")
            assert len(svg.query_selector_all("polyline")) == 2
        step("with two series the trend draws one line per series", trend)
        step("no page error", lambda: (_ for _ in ()).throw(AssertionError(errs[:3])) if errs else None)
        b.close()
finally:
    srv.terminate()
bad = [s for s in steps if s[1] != "ok"]
for n, r in steps: print(("  ok " if r == "ok" else "  FAIL "), n, "" if r == "ok" else r)
sys.exit(1 if bad else 0)
