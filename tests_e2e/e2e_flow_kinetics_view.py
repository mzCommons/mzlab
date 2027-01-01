"""Flow, the view of a kinetics-series/1 (quant.kinetics; flow/lazy/flow-views-kinetics.js): the committed synthetic series (crates/mzlab-cli/tests/data/kinetics/golden.json, the document the native and the
browser runs write) opens as one chart per ion and series with the points, the fitted curve, the band of the 95 % interval of k and k with the half-life in the caption, the UV factor strip of every file, and the
points not used drawn on the time axis with their reason; flagged points (forced, no peak taken as zero, UV factor off) are drawn apart; a formation-decay fit draws its own curve; a file that is no
kinetics-series/1 is named; the document a web run kept in OPFS is a button on the node; no axe violation, targets of 24 px.
Builds the site (no .wasm: the view is JS only). Run from the repo root: python3 tests_e2e/e2e_flow_kinetics_view.py"""
# covers: flow/lazy/flow-views-kinetics.js, flow/lazy/flow-report.js, mzlab/web/lang/en/flow-kin.js
import copy, json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, Steps
PORT = free_port(); step = steps = Steps(); errs = []

DOC = (ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "kinetics" / "golden.json").read_text(encoding="utf-8")
GOLD = json.loads(DOC)
tmp = Path(tempfile.mkdtemp(prefix="flow_kin_view_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
AXE = lib.axe_path()
OPEN = "async ([label, text]) => { await FLOW.openResult({ type: 'report', label, text: async () => text }); }"
PANEL = ".flx-res [data-kin=panel]"
# per panel: id, series, caption, the kinds of its points, the count of curve, band and UV strip marks
PANELS = """() => [...document.querySelectorAll('.flx-res [data-kin=panel]')].map(b => ({ id: b.dataset.id, series: b.dataset.series, cap: b.querySelector('figcaption').textContent,
  kinds: [...b.querySelectorAll('[data-kind]')].map(g => g.dataset.kind), tips: [...b.querySelectorAll('[data-kind]')].map(g => g.querySelector('title').textContent),
  curve: b.querySelectorAll('[data-kin=curve]').length, band: b.querySelectorAll('[data-kin=band]').length, uv: b.querySelectorAll('[data-kin=uv]').length, off: b.querySelectorAll('[data-kin=uv-off]').length }))"""

def flagged():
    """The golden document with one point of each flag: forced, no peak taken as zero, UV off, a point left out for its UV peak; and a formation-decay fit."""
    d = copy.deepcopy(GOLD)
    pt = lambda f: next(p for p in d["points"] if p["id"] == "parent" and p["file"] == f)
    pt("Fe_t10.mzML")["state"] = "forced"
    pt("Fe_t20.mzML").update(area=None, value=0, state="absent")
    next(f for f in d["files"] if f["file"] == "Fe_t30.mzML")["uv_off"] = True
    pt("Cu_t5.mzML").update(value=None, used=False, reason="no_uv_peak")
    pt("Cu_t10.mzML").update(area=None, value=None, used=False, reason="not_measured")
    d["fits"].append({"id": "unknown", "series": "", "n": 0, "error": "not_in_areas"})
    d["fits"].append({"id": "prod", "series": "Fe", "n": 7, "n_forced": 0, "n_missing": 0, "model": "formation_decay", "k1": 0.04, "k1_source": "parent:parent", "s": 5e5, "k2": 0.01,
                      "k2_ci": [0.009, 0.011], "t_max": 46.2, "sse": 1, "r2": 0.99, "spearman_time": 0.1, "reliable": True, "parent_half_life": 17.33, "tmax_over_half_life": 2.6659, "still_rising": True})
    d["products"] = [{"id": "prod", "n_series": 2, "tmax_over_half_life": {"n": 2, "n_still_rising": 1, "median": 1.8, "min": 0.9, "max": 2.6659, "at_least": ["median", "max"]}}, {"id": "none", "n_series": 1, "tmax_over_half_life": None}]
    return json.dumps(d)

try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}).new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=60000); pg.click('#nav button[data-v="flow"]'); pg.wait_for_selector("#flx-root", timeout=30000)
        wait_for_js(pg, "window.FLOW && FLOW.openKinetics && FLOW.VIEWS && FLOW.VIEWS.some(v => v.id === 'corsa')")

        def charts():
            pg.evaluate(OPEN, ["kn.json", DOC]); pg.wait_for_selector(PANEL, timeout=20000)
            got = pg.evaluate(PANELS)
            assert [(g["id"], g["series"]) for g in got] == [("parent", "Fe"), ("parent", "Cu"), ("ghost", "Fe"), ("ghost", "Cu")], got
            fe = got[0]
            assert fe["cap"].startswith("parent, series Fe: k = 0.04000 1/min (95 % interval 0.04000 to 0.04000), half-life 17.33 min, R² 1.0000, n = 7"), fe["cap"]
            assert fe["kinds"] == ["used"] * 7 and fe["curve"] == 1 and fe["band"] == 1 and fe["uv"] == 7 and fe["off"] == 0, fe
            assert got[1]["cap"].startswith("parent, series Cu: k = 0.01500 1/min") and "half-life 46.21 min" in got[1]["cap"], got[1]["cap"]
            s = pg.locator("[data-kin=summary]").inner_text()
            assert s == "4 fits of 2 ions in 2 series; 13 files, 14 points not used.", s
            assert "UV reference at 4.30 min" in pg.locator("[data-kin=uv-note]").inner_text()
            assert len(pg.locator("[data-kin=warnings] li").all()) == 2
        step("the committed series opens as one chart per ion and series: points, curve, band, k and half-life in the caption, the UV strip", charts)

        def late():
            """The same series a day later: the fit counts from its first time (`t_zero`), so the curve starts there and goes through the points."""
            d = copy.deepcopy(GOLD); d["fits"] = d["fits"][:1]; d["fits"][0]["t_zero"] = 1440
            for x in d["points"] + d["files"]: x["time_min"] = (x["time_min"] or 0) + 1440
            pg.evaluate(OPEN, ["late.json", json.dumps(d)]); wait_for_js(pg, "document.querySelectorAll('.flx-res [data-kin=panel]').length === 1")
            curve, dots = pg.evaluate("""() => { const b = document.querySelector('.flx-res [data-kin=panel]');
              return [b.querySelector('[data-kin=curve]').getAttribute('points').split(' ').map(q => q.split(',').map(Number)),
                [...b.querySelectorAll('[data-kind=used]')].map(g => g.getAttribute('transform').match(/[\\d.]+/g).map(Number))]; }""")
            dots.sort(); assert len(curve) == 81 and abs(curve[0][0] - dots[0][0]) < 0.3, (curve[0], dots[0])
            for x, y in dots: assert min(abs(cy - y) for cx, cy in curve if abs(cx - x) < 2) < 6, ((x, y), curve)
        step("a series that starts late: the curve starts at its first time and goes through the points", late)
        pg.evaluate(OPEN, ["kn.json", DOC]); wait_for_js(pg, "document.querySelectorAll('.flx-res [data-kin=panel]').length === 4")

        def absent():
            got = pg.evaluate(PANELS)
            for g in got[2:]:
                assert g["cap"] == f"ghost, series {g['series']}: not fitted (too few times); 0 points used, 7 without a peak", g["cap"]
                assert g["kinds"] == ["skipped"] * 7 and g["curve"] == 0 and g["band"] == 0, g
                assert all(t.endswith("not used, no peak") for t in g["tips"]), g["tips"]
        step("the ion without a peak is not dropped: its 7 points are drawn on the time axis with their reason, its caption says why it is not fitted", absent)

        def marks():
            pg.evaluate(OPEN, ["kf.json", flagged()]); pg.wait_for_selector(PANEL, timeout=20000)
            got = pg.evaluate(PANELS)
            fe, cu, prod = got[0], got[1], got[-1]
            assert fe["kinds"] == ["used", "used", "forced", "zero", "uvoff", "used", "used"], fe["kinds"]
            assert fe["tips"][2].endswith("(forced integration)") and fe["tips"][3].endswith("(no peak, taken as zero)") and fe["tips"][4].endswith("(UV factor off)"), fe["tips"]
            assert fe["off"] == 1 and fe["uv"] == 6, fe
            assert cu["kinds"][1] == "skipped" and cu["tips"][1] == "Cu_t5.mzML, 5.0 min: not used, no UV peak to normalize by", cu["tips"]
            assert cu["tips"][2].endswith("not used, ion window not measured"), cu["tips"]
            assert got[-2]["cap"] == "unknown: not fitted (ID missing from the areas table)", got[-2]
            assert "Unmeasured points are always excluded" in pg.locator("[data-kin=warnings]").inner_text()
            assert (prod["id"], prod["curve"], prod["band"]) == ("prod", 1, 1) and prod["cap"].startswith("prod, series Fe: formation-decay, k1 = 0.04000 1/min (parent:parent), k2 = 0.01000 1/min (95 % interval 0.009000 to 0.01100)"), prod
            assert "still rising at the last time, 2.67 half-lives of the parent" in prod["cap"], prod["cap"]
            made = pg.locator(".flx-res table", has_text="half-life of the parent").locator("tbody tr").evaluate_all("l => l.map(r => [...r.cells].map(c => c.textContent.trim()))")
            assert made == [["prod", "≥ 1.80", "0.90", "≥ 2.67", "2 / 2", "1"], ["none", "", "", "", "0 / 1", ""]], made
            legend = pg.locator(".flx-res ul[aria-label='Marks of the chart'] li").all_inner_texts()
            assert [t.strip() for t in legend] == ["used point", "forced integration", "no peak, taken as zero", "UV factor off", "not used (drawn on the time axis)"], legend
        step("flagged points are drawn apart with their reason on hover; a formation-decay fit draws its curve and band", marks)

        def tables():
            pg.evaluate(OPEN, ["kn.json", DOC]); pg.wait_for_selector(PANEL)
            cap = pg.locator(".flx-res caption", has_text="Files of kn.json"); assert "13 of 13 rows" in cap.inner_text(), cap.inner_text()
            ch = pg.locator(".flx-res caption", has_text="Automatic choices of kn.json"); assert "1 of 1 rows" in ch.inner_text(), ch.inner_text()
            n = pg.evaluate("document.querySelectorAll('.flx-res [data-kin=chart]').length"); assert n == 4
            has = pg.evaluate("[...document.querySelectorAll('.flx-res [data-kin=chart]')].every(s => s._tdBtn || s.closest('figure').querySelector('table'))")
            assert has, "every chart has its data table"
        step("each chart has its data table; the files with their UV factors and the automatic choices are tables", tables)

        def other():
            pg.evaluate(OPEN, ["x.json", json.dumps({"format": "kinetics-series/2"})])
            pg.wait_for_selector(".flx-res p[role=status]"); t = pg.locator(".flx-res p[role=status]").inner_text()
            assert "is not a run report" in t, t
            got = pg.evaluate("() => { const h = document.createElement('div'); FLOW.openKinetics(h, { format: 'x' }, 'y.json'); return h.textContent; }")
            assert got == "y.json is not a kinetics-series/1 document, so there is nothing to show here.", got
        step("a file that is no kinetics-series/1 is named", other)

        def kept():
            pg.evaluate("""async (doc) => { let d = await navigator.storage.getDirectory(); for (const p of ['mzlab', 'flow']) d = await d.getDirectoryHandle(p, { create: true });
              const w = await (await d.getFileHandle('kn.json', { create: true })).createWritable(); await w.write(doc); await w.close(); }""", DOC)
            got = pg.evaluate("""() => {
              const S = document.querySelector('.flx-list').__flow;
              S.plan.inputs = [{ name: 'a.csv', sha256: '', type: 'report' }, { name: 's.json', sha256: '', type: 'samples' }];
              S.plan.steps = [{ id: 'kn', step: 'quant.kinetics@1', in: { areas: 'file:a.csv', samples: 'file:s.json' } }];
              const blocks = FLOW.extraResults.map(f => f(S, { ids: ['kn'] })).filter(Boolean).filter(e => e.dataset.kin === 'kept');
              window.__blk = blocks[0]; return blocks.length;
            }""")
            assert got == 1, got
            wait_for_js(pg, "window.__blk.querySelectorAll('button').length === 1")
            assert pg.evaluate("window.__blk.querySelector('button').title") == "Open kn.json"
            pg.evaluate("window.__blk.querySelector('button').click()"); pg.wait_for_selector(PANEL)
            assert len(pg.evaluate(PANELS)) == 4
        step("the document a web run kept in OPFS is a button on the node and opens the view", kept)

        def access():
            pg.evaluate(OPEN, ["kn.json", DOC]); pg.wait_for_selector(PANEL)
            small = pg.evaluate("[...document.querySelectorAll('.flx-res button')].filter(b => { const r = b.getBoundingClientRect(); return r.width && (r.width < 24 || r.height < 24); }).map(b => b.className + ' ' + Math.round(b.getBoundingClientRect().width) + 'x' + Math.round(b.getBoundingClientRect().height))")
            assert not small, small
            if AXE:
                pg.add_script_tag(path=AXE)
                v = pg.evaluate("axe.run('.flx-res', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact]))")
                assert not v, v
        step("the buttons are at least 24 px; axe has no serious or critical violation", access)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
