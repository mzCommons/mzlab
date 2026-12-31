"""Flow, the view of a competition/1 (quant.competition; flow/lazy/flow-views-competition.js): two committed documents of synthetic runs (tests/data/competition, invented values, written by `mzlab-cli flow run`).
The saturation case opens with the rate of every run, one curve per matrix, K, the scavenging rates and their difference; the straight-line case shows the slope and no K. Equations, units, choices and
warnings of the document are written; the chart has its data table; the document a web run kept in OPFS is a button on the node; keyboard, 24 px targets, no axe violation.
Builds the site (no .wasm: the view is JS only). Run from the repo root: python3 tests_e2e/e2e_flow_competition_view.py"""
# covers: flow/lazy/flow-views-competition.js, flow/lazy/flow-report.js, mzlab/web/lang/en/flow-comp.js
import json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, Steps
PORT = free_port(); step = steps = Steps(); errs = []

BENT, STRAIGHT = ((ROOT / "tests" / "data" / "competition" / f"{n}.json").read_text(encoding="utf-8") for n in ("saturation", "straight"))
tmp = Path(tempfile.mkdtemp(prefix="flow_comp_view_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
AXE = lib.axe_path()
OPEN = "async ([label, text]) => { await FLOW.openResult({ type: 'report', label, text: async () => text }); }"
CHART = ".flx-res [data-comp=chart]"
MARKS = """() => { const s = document.querySelector('.flx-res [data-comp=chart]'); return { curves: [...s.querySelectorAll('[data-comp=curve]')].map(e => [e.dataset.matrix, e.getAttribute('stroke-dasharray')]),
  runs: s.querySelectorAll('[data-comp=run]').length, intervals: s.querySelectorAll('[data-comp=interval]').length, table: !!(s._tdBtn || s.closest('figure').querySelector('table')) }; }"""

try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1280, "height": 900}).new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=60000); pg.click('#nav button[data-v="flow"]'); pg.wait_for_selector("#flx-root", timeout=30000)
        wait_for_js(pg, "window.FLOW && FLOW.openCompetition && FLOW.VIEWS && FLOW.VIEWS.some(v => v.id === 'corsa')")
        fits = lambda: pg.locator(".flx-res table", has_text="Fit of each matrix").locator("tbody tr").evaluate_all("l => l.map(r => [...r.cells].map(c => c.textContent.trim()))")

        def saturation():
            pg.evaluate(OPEN, ["cs.json", BENT]); pg.wait_for_selector(CHART, timeout=20000)
            got, doc = pg.evaluate(MARKS), json.loads(BENT)
            assert got == {"curves": [["blank", ""], ["sample", "6 4"]], "runs": 10, "intervals": 10, "table": True}, got
            rows = fits()
            assert [r[:3] for r in rows] == [["Blank", "5", "saturation curve"], ["Sample", "5", "saturation curve"]], rows
            assert all(r[3] == f"{m['k']:.4g}".rstrip("0").rstrip(".") and r[7] != "–" and r[5] == "–" for r, m in zip(rows, doc["matrices"])), rows
            t = pg.locator("[data-comp=difference]").inner_text()
            assert t.startswith("Sample minus blank: ") and "95 % interval" in t and "a maximum rate for each" in t, t
            assert pg.locator("[data-comp=equations] li").all_inner_texts() == list(doc["equations"].values())
            assert "Concentration in uM" in pg.locator("[data-comp=units]").inner_text()
            assert "(invented)" in pg.locator("[data-comp=probe]").inner_text()
            assert pg.locator("[data-comp=choices] li").count() == len(doc["choices"]) and pg.locator("[data-comp=warnings]").count() == 0
        step("saturation: the runs with their intervals, one curve per matrix, K, scavenging, the difference, equations, units and choices", saturation)

        def straight():
            pg.evaluate(OPEN, ["cl.json", STRAIGHT]); wait_for_js(pg, "document.querySelector('.flx-res [data-comp=warnings]') !== null")
            rows = fits()
            assert [r[2] for r in rows] == ["straight line"] * 2, rows
            assert all(r[3] == "–" and r[4] == "–" and r[5] != "–" and r[7] == "–" for r in rows), rows
            assert pg.locator("[data-comp=difference]").inner_text() == "No difference between blank and sample."
            assert "K is not determined" in pg.locator("[data-comp=warnings]").inner_text()
            assert len(pg.evaluate(MARKS)["curves"]) == 2
        step("straight line: the slope, no K, no difference, the warnings of the report", straight)

        def kept():
            pg.evaluate("""async (doc) => { let d = await navigator.storage.getDirectory(); for (const p of ['mzlab', 'flow']) d = await d.getDirectoryHandle(p, { create: true });
              const w = await (await d.getFileHandle('cm.json', { create: true })).createWritable(); await w.write(doc); await w.close(); }""", BENT)
            got = pg.evaluate("""() => {
              const S = document.querySelector('.flx-list').__flow;
              S.plan.inputs = [{ name: 'runs.csv', sha256: '', type: 'report' }];
              S.plan.steps = [{ id: 'cm', step: 'quant.competition@1', in: { runs: 'file:runs.csv' } }];
              const blocks = FLOW.extraResults.map(f => f(S, { ids: ['cm'] })).filter(Boolean).filter(e => e.dataset.comp === 'kept');
              window.__blk = blocks[0]; return blocks.length;
            }""")
            assert got == 1, got
            wait_for_js(pg, "window.__blk.querySelectorAll('button').length === 1")
            pg.evaluate("window.__blk.querySelector('button').click()"); pg.wait_for_selector(CHART)
        step("the document a web run kept in OPFS is a button on the node and opens the view", kept)

        def access():
            pg.evaluate(OPEN, ["cs.json", BENT]); pg.wait_for_selector(CHART)
            small = pg.evaluate("[...document.querySelectorAll('.flx-res button')].filter(b => { const r = b.getBoundingClientRect(); return r.width && (r.width < 24 || r.height < 24); }).map(b => b.className)")
            assert not small, small
            assert pg.evaluate("(() => { const b = document.querySelector('.flx-res [data-comp=chart]')._tdBtn; if (!b) return true; b.focus(); return document.activeElement === b; })()")
            for w, h in ((1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h})
                assert pg.evaluate("(() => { const r = document.querySelector('.flx-res [data-comp=chart]').getBoundingClientRect(); return r.right <= innerWidth + 1; })()"), w
                pg.locator(".flx-res [data-comp=figure]").screenshot(path=f"/tmp/flow_comp_{w}.png")
            pg.set_viewport_size({"width": 1280, "height": 900})
            if AXE:
                pg.add_script_tag(path=AXE)
                v = pg.evaluate("axe.run('.flx-res', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact]))")
                assert not v, v
        step("keyboard reaches the data table, targets of 24 px, the chart fits on a tablet, axe finds nothing serious", access)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
