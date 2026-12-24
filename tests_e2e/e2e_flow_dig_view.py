"""Flow, the view of the low-resolution Dig (tp.dig_lr; flow/lazy/flow-views-dig.js): the Dig of the synthetic demo series with the shape gates on
(crates/mzlab-cli/tests/data/dig/dig_gates.json, written by flow_lr_gates_tests.rs) opens with the peak checks and the gates of the run, one line per row,
and the points of the first row with a point the gates forced, each with its shape checks; another row's button shows its points; with the gates off
the line says so and no shape column is drawn; the form of tp.dig_lr offers the gates under «More» and, untouched, writes none of them into the plan;
a file that is no Dig is named; no axe violation, targets of 24 px.
Builds the site (no .wasm: the view is JS only). Run from the repo root: python3 tests_e2e/e2e_flow_dig_view.py"""
# covers: flow/
import copy, json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js
PORT = free_port(); steps = []; errs = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:1500]))

DOC = (ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "dig" / "dig_gates.json").read_text(encoding="utf-8")
GOLD = json.loads(DOC)
tmp = Path(tempfile.mkdtemp(prefix="flow_dig_view_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
AXE = lib.axe_path()
OPEN = """async ([label, text]) => {
  await FLOW.openResult({ type: 'report', label, text: async () => text });
}"""
PRESSED = "() => [...document.querySelectorAll('.flx-res [data-dig=rows] button[aria-pressed=true]')].map(b => b.textContent)"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}).new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=60000); pg.click('#nav button[data-v="flow"]'); pg.wait_for_selector("#flx-root", timeout=30000)
        wait_for_js(pg, "window.FLOW && FLOW.VIEWS && FLOW.VIEWS.some(v => v.id === 'dig')")

        def rows():
            pg.evaluate(OPEN, ["dig.dig.json", DOC]); pg.wait_for_selector(".flx-res [data-dig=rows] table", timeout=20000)
            assert pg.locator(".flx-res h3").inner_text().startswith("Low-resolution Dig: dig.dig.json"), pg.locator(".flx-res h3").inner_text()
            assert pg.locator("[data-dig=counts]").inner_text() == "12 rows: 1 candidates of the rules, 11 unexpected ions; parent m/z 364.0737.", pg.locator("[data-dig=counts]").inner_text()
            assert pg.locator("[data-dig=checks]").inner_text() == "Peak checks: S/N at least 5, FWHM at most 60 s, at least 5 scans."
            g = pg.locator("[data-dig=gates]").inner_text()
            assert g == "Shape gates: scans over half height at least 4, FWHM at most off, asymmetry at most 3. A peak that misses one is forced, its area kept.", g
            head = [h.strip() for h in pg.locator(".flx-res [data-dig=rows] thead th").all_inner_texts()]
            assert head == ["Product", "Kind", "m/z", "RT (min)", "Score", "Label", "Points with a peak", "Forced by shape"], head
            first = [t.strip() for t in pg.locator(".flx-res [data-dig=rows] tbody tr").first.locator("td").all_inner_texts()]
            assert first == ["Parent", "candidate", "364.0737", "14.33", "", "parent", "4", "1"], first
            assert pg.locator(".flx-res [data-dig=rows] caption").inner_text() == "Rows: 12 of 12"
        step("the Dig with the gates on opens with the peak checks, the gates of the run and one line per row with the points the gates forced", rows)

        def forced():
            assert pg.evaluate(PRESSED) == ["Parent"], pg.evaluate(PRESSED)
            pts = pg.locator(".flx-res [data-dig=points]")
            assert pts.locator("caption").inner_text() == "Points of Parent: 5"
            head = [h.strip() for h in pts.locator("thead th").all_inner_texts()]
            assert head == ["File", "Role", "Time", "Area", "S/N", "State", "Shape checks"], head
            miss = pts.locator("tbody tr[data-shape=missed]")
            assert miss.count() == 1 and miss.get_attribute("data-file") == "FullScan-15min.mzML" and miss.get_attribute("data-state") == "forced"
            checks = [t.strip() for t in miss.locator("li").all_inner_texts()]
            assert checks == ["Scans over half height 2 (at least 4): missed", "FWHM (s) 1.99 (off): passed", "Asymmetry 1.5 (at most 3): passed"], checks
            assert miss.locator("li[data-pass=false]").evaluate("e => getComputedStyle(e).fontWeight") == "700"
        step("the points of the first row with a forced point show each shape check, the missed one named", forced)

        def other_row():
            states = [{q["state"] for q in r["points"]} for r in GOLD["rows"]]
            at = next(i for i, s in enumerate(states) if i and "absent" in s and "forced" not in s); name = GOLD["rows"][at]["tp_name"]
            pg.locator(".flx-res [data-dig=rows] tbody tr").nth(at).locator("button").click()
            assert pg.evaluate(PRESSED) == [name], pg.evaluate(PRESSED)
            pts = pg.locator(".flx-res [data-dig=points]")
            assert pts.locator("caption").inner_text() == f"Points of {name}: 5"
            assert pts.locator("tbody tr[data-shape=missed]").count() == 0
            assert "not checked" in pts.locator("tbody tr[data-state=absent]").first.inner_text()
        step("another row's button shows its points; a cell the checks did not reach says so", other_row)

        def off():
            doc = copy.deepcopy(GOLD)
            for k in ("min_half", "max_fwhm", "max_asym"): doc["settings"].pop(k, None)
            for r in doc["rows"]:
                for q in r["points"]: q.pop("shape_checks", None)
            pg.evaluate(OPEN, ["off.json", json.dumps(doc)]); pg.wait_for_selector(".flx-res [data-dig=rows] table")
            assert pg.locator("[data-dig=gates]").inner_text() == "Shape gates: off."
            assert "Forced by shape" not in pg.locator(".flx-res [data-dig=rows] thead").inner_text()
            assert "Shape checks" not in pg.locator(".flx-res [data-dig=points] thead").inner_text()
        step("with the gates off the line says so and no shape column is drawn", off)

        def form():
            got = pg.evaluate("""() => {
              const S = document.querySelector('.flx-list').__flow, inst = { id: 'dig', step: 'tp.dig_lr@1', in: {} };
              const step = FLOW.stepOf ? FLOW.stepOf(S.reg, inst) : S.reg.byId.get('tp.dig_lr');
              const box = FLOW.form(inst, step, () => {}), more = box.querySelector('details');
              const label = id => { const l = box.querySelector('label[for="fl-' + id + '"]'); return l ? l.textContent : null; };
              const main = ['min_snr', 'max_fwhm_s', 'min_points'].map(k => label('p-dig-' + k));
              const gates = ['min_half', 'max_fwhm', 'max_asym'].map(k => [label('m-dig-' + k), !!more.querySelector('#fl-m-dig-' + k), box.querySelector('#fl-m-dig-' + k).value]);
              return { main, gates, open: more.open, params: inst.params || null };
            }""")
            assert got["main"] == ["Min. S/N of a peak", "Max. FWHM of a peak (s)", "Min. scans of a peak"], got
            assert got["gates"] == [["Min. scans over half height", True, "0"], ["Max. width (FWHM) (s)", True, "0"], ["Max. asymmetry", True, "0"]], got
            assert got["open"] is False and got["params"] is None, "untouched gates stay under More and write nothing into the plan"
        step("the Dig form offers the three shape gates under More beside the peak checks; left at 0 they write nothing into the plan", form)

        def other():
            pg.evaluate(OPEN, ["x.dig.json", json.dumps({"schema": "pair/1"})])
            pg.wait_for_selector(".flx-res [role=alert]"); assert "x.dig.json is not the result of a low-resolution Dig" in pg.locator(".flx-res [role=alert]").inner_text()
        step("a file that is no Dig is named", other)

        def access():
            pg.evaluate(OPEN, ["dig.dig.json", DOC]); pg.wait_for_selector(".flx-res [data-dig=points] table")
            small = pg.evaluate("[...document.querySelectorAll('.flx-res button')].filter(b => { const r = b.getBoundingClientRect(); return r.width < 24 || r.height < 24; }).map(b => b.textContent + ' ' + Math.round(b.getBoundingClientRect().width) + 'x' + Math.round(b.getBoundingClientRect().height))")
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
