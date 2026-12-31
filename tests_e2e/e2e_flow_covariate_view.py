"""Flow, the view of a covariate/1 (table.covariate; flow/lazy/flow-views-covariate.js), with an invented document: one line per feature and stratum with its counts and statistics, the columns left out
and the choices listed with their reason, sorting by button with aria-sort and missing values last, the points of a line opened with the keyboard and kept after a sort; no axe violation.
Builds the site (no .wasm: the view is JS only). Run from the repo root: python3 tests_e2e/e2e_flow_covariate_view.py"""
# covers: flow/lazy/flow-views-covariate.js, flow/lazy/flow-form.js, flow/lazy/flow-sortable.js, flow/lazy/flow-report.js, mzlab/web/lang/en/flow-conditions.js
import json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, Steps
PORT = free_port(); step = steps = Steps(); errs = []


def stratum(name, n, rho, p, why=None):
    return dict(stratum=name, n_units=n, missing=1, descriptive=why, rho=rho, interval=None if rho is None else [rho - 0.2, rho + 0.1], p=p, q=p,
                points=[[f"u{i}", 2 + i, 10 * (i + 1)] for i in range(n)])


DOC = json.dumps(dict(schema="covariate/1", table="t.csv", table_sha256="a" * 64, samples_sha256="b" * 64, variable="pH", unit="reactor_id", quantity="area", samples=6,
                      excluded=[dict(file="blank.mzML", reason="control")], unmatched=["extra.mzML"], choices=[dict(key="min_units", value=4, reason="default")],
                      rows=[dict(id="1", mz=100.5, rt_min=1.5, rank=1, strata=[stratum("low|light", 4, 0.9, 0.0001)]),
                            dict(id="2", mz=200.5, rt_min=2.5, rank=2, strata=[stratum("low|light", 2, None, None, "few_units")]),
                            dict(id="3", mz=300.5, rt_min=3.5, rank=3, strata=[stratum("low|light", 5, -0.5, 0.4)])]))
tmp = Path(tempfile.mkdtemp(prefix="flow_cov_view_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
AXE = lib.axe_path()
ROWS = "() => [...document.querySelectorAll('.flx-res [data-covariate=rows] > table > tbody > tr')].map(r => r.dataset.id)"

try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1280, "height": 800}).new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=60000); pg.click('#nav button[data-v="flow"]'); pg.wait_for_selector("#flx-root", timeout=30000)
        wait_for_js(pg, "window.FLOW && FLOW.openCovariate && FLOW.VIEWS && FLOW.VIEWS.some(v => v.id === 'corsa')")

        def shown():
            pg.evaluate("async text => { await FLOW.openResult({ type: 'report', label: 'covariate.json', text: async () => text }); }", DOC)
            pg.wait_for_selector(".flx-res [data-covariate=rows]", timeout=20000)
            assert pg.evaluate(ROWS) == ["1", "2", "3"]
            counts = pg.locator("[data-covariate=counts]").inner_text()
            assert counts == "Variable pH, independent unit reactor_id: 6 sample columns, 1 left out, 1 not in the samples file.", counts
            pg.click("[data-covariate=left] summary")
            assert pg.locator("[data-covariate=left] li").all_inner_texts() == ["blank.mzML: a control", "extra.mzML: no row in the samples file"]
            assert "descriptive: too few independent units" in pg.locator("tr[data-id='2']").inner_text()
        step("every line with its counts, the columns left out with their reason", shown)

        def sorting():
            head = pg.locator("[data-covariate=rows] th", has=pg.locator("button[data-sort=rho]"))
            pg.click("button[data-sort=rho]")
            assert pg.evaluate(ROWS) == ["3", "1", "2"] and head.get_attribute("aria-sort") == "ascending"
            pg.click("button[data-sort=rho]")
            assert pg.evaluate(ROWS) == ["1", "3", "2"] and head.get_attribute("aria-sort") == "descending"
        step("sorting by rho: aria-sort follows, the line without a value stays last", sorting)

        def points():
            box = pg.locator("tr[data-id='1'] summary"); box.focus(); box.press("Enter")
            wait_for_js(pg, "document.querySelectorAll(\"tr[data-id='1'] details tbody tr\").length === 4")
            assert box.bounding_box()["height"] >= 24
            pg.click("button[data-sort=rank]")
            assert pg.locator("tr[data-id='1'] details").get_attribute("open") is not None
        step("the points of a line open with the keyboard and stay open after a sort", points)

        def category():
            doc = json.loads(DOC)
            doc.update(variable="lamp", categories=["led", "uv"])
            line = doc["rows"][0]["strata"][0]
            line.update(rho=None, interval=None, effect=0.77, points=[["u0", 0, 10], ["u1", 0, 11], ["u2", 1, 30], ["u3", 1, 31]])
            doc["rows"] = doc["rows"][:1]
            pg.evaluate("async text => { await FLOW.openResult({ type: 'report', label: 'lamp.json', text: async () => text }); }", json.dumps(doc))
            host = pg.locator(".flx-res [data-covariate=rows]").last
            wait_for_js(pg, "[...document.querySelectorAll('.flx-res [data-covariate=rows]')].pop().innerText.includes('0.77')")
            assert "Effect (0 to 1)" in host.inner_text() and "Interval" not in host.inner_text()
            host.locator("summary").first.click()
            wait_for_js(pg, "[...document.querySelectorAll('.flx-res [data-covariate=rows]')].pop().innerText.includes('uv')")
        step("a text variable shows its effect and the category of each point", category)

        def paths():
            doc = json.loads(DOC)
            line = doc["rows"][0]["strata"][0]
            line.update(n_units=3, n_observations=12, variable_time_rho=-0.1, points=[[f"a|r{u}", 4 + [1, 3, 0, 2][t] + u / 10, 20 * u + 10 * [1, 3, 0, 2][t] + 5, 5 * t] for u in range(3) for t in range(4)])
            flat = stratum("low|light|positive", 3, None, None, "follows_time")
            flat.update(n_observations=12, variable_time_rho=0.99)
            doc["rows"] = [doc["rows"][0], dict(id="9", mz=1.5, rt_min=1, rank=2, strata=[flat])]
            doc.update(design="within", choices=[dict(key="polarities", value="apart", reason="never pooled")])
            pg.evaluate("async text => { await FLOW.openResult({ type: 'report', label: 'within.json', text: async () => text }); }", json.dumps(doc))
            wait_for_js(pg, "[...document.querySelectorAll('.flx-res [data-covariate=rows]')].pop().innerText.includes('Rho inside units')")
            host = pg.locator(".flx-res [data-covariate=rows]").last
            said = host.inner_text()
            assert "Group" in said and "descriptive: the variable follows time (0.99)" in said and "low, light, positive" in said, said
            box = host.locator("tr[data-id='1'] summary"); box.focus(); box.press("Enter")
            figure = host.locator("tr[data-id='1'] [data-covariate=paths]")
            figure.wait_for()
            assert figure.locator("polyline").count() == 3 and figure.locator("circle").count() == 12
            assert figure.locator("[data-covariate=keys] li").all_inner_texts() == ["a, r0", "a, r1", "a, r2"]
            assert "3 units" in figure.locator("svg[role=img]").get_attribute("aria-label")
            dashes = figure.locator("polyline").evaluate_all("all => all.map(e => e.getAttribute('stroke-dasharray'))")
            assert len(set(dashes)) == 3, dashes
            assert host.locator("tr[data-id='1'] details table thead th").all_inner_texts()[1] == "Time (min)"
            figure.scroll_into_view_if_needed(); pg.screenshot(path="/tmp/covariate-paths.png")
        step("a variable measured inside the units: one path per unit, told apart by dashes, and its points with their time", paths)

        def choose():
            # the step's settings offer the columns of the sample list
            got = pg.evaluate("""() => {
                FLOW.sampleLists = () => [{ columns: [{ name: "ph", kind: "number" }, { name: "vessel", kind: "category" }] }];
                const step = { id: "table.covariate", params: { type: "object", properties: {
                    variable: { type: "string", title: "Variable", default: "concentration" },
                    unit: { type: "string", title: "Independent unit", default: "reactor_id" } } } };
                const form = FLOW.form({ id: "c", step: "table.covariate@1", params: {} }, step, () => {});
                return [...form.querySelectorAll("input[list]")].map(i => [...form.querySelector("#" + i.getAttribute("list")).options].map(o => o.value));
            }""")
            assert got == [["concentration", "ph", "vessel"], ["reactor_id", "sample_id", "ph", "vessel"]], got
        step("the variable and the unit are offered from the sample columns", choose)

        def axe():
            if not AXE: return
            pg.add_script_tag(path=AXE)
            found = pg.evaluate("async () => (await axe.run(document.querySelector('.flx-res').parentElement)).violations.map(v => v.id)")
            assert not found, found
        step("no axe violation", axe)
        pg.screenshot(path="/tmp/covariate.png")
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
