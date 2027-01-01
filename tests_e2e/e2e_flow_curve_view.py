"""Flow, the view of a calibration/1 (quant.curve; flow/lazy/flow-views-curve.js): the committed synthetic curves (crates/mzlab-cli/tests/data/calibration/golden.json, the document the native and the
browser runs write) open as one chart per analyte with the standards, the line drawn from a and b, the residuals below and LOD/LOQ on the concentration axis; the caption carries the equation, R², n,
s(y/x), range and the limits with their method; the standard the user excluded is drawn apart at its response with the user's reason on hover; a standard without a response is drawn on the axis
(never dropped); a curve that could not be fitted keeps its standards; each curve has its standards table with accuracy; the curves and the log are tables; a file that is no calibration/1 is
named; the document a web run kept in OPFS is a button on the node; clicking a standard (or its row) writes `analyte|sample|reason` into the `exclude` parameter of the step on the page
(reason required) and restoring removes exactly that entry; without the step the view says it is read only; a row of the table a quant.curve step reads as its responses links
to the curve of its analyte (focused), and only then; no axe violation, targets of 24 px.
Builds the site (no .wasm: the view is JS only). Run from the repo root: python3 tests_e2e/e2e_flow_curve_view.py"""
# covers: flow/lazy/flow-views-curve.js, flow/lazy/flow-report.js, flow/lazy/flow-results.js, mzlab/web/lang/en/flow-cal.js
import copy, json, shutil, socket, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js, Steps
PORT = free_port(); step = steps = Steps(); errs = []

DOC = (ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "calibration" / "golden.json").read_text(encoding="utf-8")
RESP = (ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "calibration" / "responses.csv").read_text(encoding="utf-8")
GOLD = json.loads(DOC)
tmp = Path(tempfile.mkdtemp(prefix="flow_cal_view_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(tmp / "site")], check=True)
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(2000):
    try: socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError: pass
AXE = lib.axe_path()
OPEN = "async ([label, text]) => { await FLOW.openResult({ type: 'report', label, text: async () => text }); }"
PANEL = ".flx-res [data-cal=panel]"
# per panel: analyte, caption, the kinds and parts of its marks with their hover texts, the count of line and LOD/LOQ marks, the end points of the line
PANELS = """() => [...document.querySelectorAll('.flx-res [data-cal=panel]')].map(b => ({ analyte: b.dataset.analyte, cap: b.querySelector('figcaption').textContent,
  marks: [...b.querySelectorAll('[data-kind]')].map(g => [g.dataset.kind, g.dataset.part, g.querySelector('title').textContent]),
  line: b.querySelectorAll('[data-cal=line]').length, lod: b.querySelectorAll('[data-cal=lod]').length, loq: b.querySelectorAll('[data-cal=loq]').length,
  table: [...b.querySelectorAll('table tbody tr')].map(r => [...r.cells].map(c => c.textContent)) }))"""

def absent():
    """The golden document with one standard of A that has no response (as `curve.rs` writes it: y, fit-dependent fields and weight null) and analyte B not fitted."""
    d = copy.deepcopy(GOLD)
    a, b = d["curves"]
    a["points"][2].update(y=None, weight=None, used=False, reason="no_response", residual=None, back=None, accuracy_pct=None, state="absent", sn=None)
    b.update(error="err.flow.curve.singular", a=None, b=None, c=None, r2=None, s_yx=None, s_w=None, range=None, lod=[], loq=[])
    for p in b["points"]: p.update(fit=None, residual=None, back=None, accuracy_pct=None)
    return json.dumps(d)

try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}).new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=60000); pg.click('#nav button[data-v="flow"]'); pg.wait_for_selector("#flx-root", timeout=30000)
        wait_for_js(pg, "window.FLOW && FLOW.openCurve && FLOW.VIEWS && FLOW.VIEWS.some(v => v.id === 'corsa')")

        def charts():
            pg.evaluate(OPEN, ["cu.json", DOC]); pg.wait_for_selector(PANEL, timeout=20000)
            got = pg.evaluate(PANELS)
            assert [g["analyte"] for g in got] == ["A", "B"], got
            a = got[0]
            assert a["cap"] == ("A / IS: y = 0.005309 + 0.02446·x, R² 0.9999, 8 of 8 standards used, s(y/x) 0.004901, range 0.5 to 100 ng/mL; "
                                "LOD 0.1195 ng/mL (ICH, 3.3 s(lowest standard) / slope); 0.075 ng/mL (S/N 3 from the lowest standard, extrapolated); "
                                "LOQ 0.3622 ng/mL (ICH, 10 s(lowest standard) / slope); 0.25 ng/mL (S/N 10 from the lowest standard, extrapolated)"), a["cap"]
            assert [m[:2] for m in a["marks"]] == [["used", "point"], ["used", "residual"]] * 8, a["marks"]
            assert a["line"] == 1 and a["lod"] == 2 and a["loq"] == 2, a
            assert a["marks"][0][2] == "std1 (L1), 0.5 ng/mL: response 0.01829, weight 2, residual 0.0007461, accuracy 106.1 %", a["marks"][0][2]
            s = pg.locator("[data-cal=summary]").inner_text()
            assert s == "2 calibration lines (0 not fitted); signal area, model linear, weight 1/x, through the origin: no; 1 standards excluded, 0 without a response.", s
            # the line is drawn from a and b alone: std7 of A (residual -6.8e-5) sits on it, within a pixel of the line interpolated at its concentration
            off = pg.evaluate("""() => { const f = document.querySelector('.flx-res [data-cal=panel]'), pl = f.querySelector('[data-cal=line]').getAttribute('points').trim().split(' ').map(s => s.split(',').map(Number));
              const g = [...f.querySelectorAll('[data-part=point]')][6], [px, py] = g.getAttribute('transform').match(/[-\\d.]+/g).map(Number);
              const i = pl.findIndex(q => q[0] >= px), [x0, y0] = pl[i - 1], [x1, y1] = pl[i]; return [pl.length, Math.abs(y0 + (y1 - y0) * (px - x0) / (x1 - x0) - py)]; }""")
            assert off[0] == 81 and off[1] < 1, off
        step("the committed curves open as one chart per analyte: standards, line, residuals, LOD/LOQ marks; equation, R², limits with method in the caption", charts)

        def excluded():
            bb = pg.evaluate(PANELS)[1]
            assert bb["cap"].startswith("B / IS: y = 0.002297 + 0.01501·x, R² 0.9994, 7 of 8 standards used,"), bb["cap"]
            ex = [m for m in bb["marks"] if m[0] == "excluded"]
            assert [m[1] for m in ex] == ["point", "residual"], bb["marks"]
            assert ex[0][2] == "std8 (L8), 100 ng/mL: response 1.266, weight –, residual -0.237, accuracy 84.2 %; excluded, excluded by the user (saturated detector)", ex[0][2]
            row = bb["table"][7]
            assert row[0] == "std8" and row[5] == "no" and row[6] == "excluded by the user (saturated detector)" and row[10] == "84.2", row
        step("the standard the user excluded is drawn apart at its response, with the user's reason on hover and in the table", excluded)

        def missing():
            pg.evaluate(OPEN, ["cx.json", absent()]); pg.wait_for_selector(PANEL, timeout=20000)
            a, bb = pg.evaluate(PANELS)
            out = [m for m in a["marks"] if m[0] == "absent"]
            assert len(out) == 1 and out[0][1] == "point" and out[0][2] == "std3 (L3), 2 ng/mL: not used, no response", a["marks"]
            assert a["table"][2][3] == "–" and a["table"][2][6] == "no response", a["table"][2]
            assert bb["cap"] == "B / IS: not fitted (The standards do not hold this model: too few distinct concentrations.); 7 of 8 standards usable", bb["cap"]
            assert bb["line"] == 0 and bb["lod"] == 0 and len([m for m in bb["marks"] if m[1] == "point"]) == 8, bb
            s = pg.locator("[data-cal=summary]").inner_text()
            assert "(1 not fitted)" in s and "1 standards excluded, 1 without a response." in s, s
        step("a standard without a response is drawn on the axis with its reason; a curve not fitted keeps its standards and says why", missing)

        def tables():
            pg.evaluate(OPEN, ["cu.json", DOC]); pg.wait_for_selector(PANEL)
            got = pg.evaluate(PANELS)
            assert [len(g["table"]) for g in got] == [8, 8], got
            assert got[0]["table"][0] == ["std1", "L1", "0.5", "0.01829", "2", "yes", "", "0.01754", "0.0007461", "0.5305", "106.1", "detected", "20"], got[0]["table"][0]
            cap = pg.locator(".flx-res caption", has_text="Calibration lines of cu.json"); assert "2 of 2 rows" in cap.inner_text(), cap.inner_text()
            lg = pg.locator(".flx-res caption", has_text="Automatic choices and exclusions of cu.json"); assert "3 of 3 rows" in lg.inner_text(), lg.inner_text()
            # the blank of the invented series is a third of the lowest standard: the log says it in words
            assert "blank over 20% of the lowest standard" in lg.locator("xpath=..").inner_text(), lg.locator("xpath=..").inner_text()
            has = pg.evaluate("[...document.querySelectorAll('.flx-res [data-cal=chart]')].every(s => s._tdBtn || s.closest('figure').querySelector('table'))")
            assert has, "every chart has its data table"
        step("each curve has its standards table with accuracy; the curves and the log are tables", tables)

        def matrix():
            d = copy.deepcopy(GOLD)
            d["curves"][0]["matrix_effect"] = [{"matrix": "plasma", "pct": -20.04, "u_pct": 1.26}, {"matrix": "urine", "pct": None, "u_pct": None}]
            pg.evaluate(OPEN, ["mx.json", json.dumps(d)]); pg.wait_for_selector(PANEL)
            cap = pg.locator(".flx-res caption", has_text="Matrix effect of mx.json"); assert "2 of 2 rows" in cap.inner_text(), cap.inner_text()
            rows = cap.locator("xpath=..").locator("tbody tr")
            assert [rows.nth(i).locator("th, td").all_inner_texts() for i in (0, 1)] == [["A", "plasma", "", "-20.0", "1.3"], ["A", "urine", "", "–", "–"]], rows.all_inner_texts()
        step("the matrix effect is a table of numbers and their uncertainty", matrix)

        def other():
            pg.evaluate(OPEN, ["x.json", json.dumps({"format": "calibration/2"})])
            pg.wait_for_selector(".flx-res p[role=status]"); t = pg.locator(".flx-res p[role=status]").inner_text()
            assert "is not a run report" in t, t
            got = pg.evaluate("() => { const h = document.createElement('div'); FLOW.openCurve(h, { format: 'x' }, 'y.json'); return h.textContent; }")
            assert got == "y.json is not a calibration/1 document, so there is nothing to show here.", got
        step("a file that is no calibration/1 is named", other)

        def kept():
            pg.evaluate("""async (doc) => { let d = await navigator.storage.getDirectory(); for (const p of ['mzlab', 'flow']) d = await d.getDirectoryHandle(p, { create: true });
              const w = await (await d.getFileHandle('cu.json', { create: true })).createWritable(); await w.write(doc); await w.close(); }""", DOC)
            got = pg.evaluate("""() => {
              const S = document.querySelector('.flx-list').__flow;
              S.plan.inputs = [{ name: 'r.csv', sha256: '', type: 'report' }, { name: 's.csv', sha256: '', type: 'report' }];
              S.plan.steps = [{ id: 'cu', step: 'quant.curve@1', in: { responses: 'file:r.csv', standards: 'file:s.csv' } }];
              const blocks = FLOW.extraResults.map(f => f(S, { ids: ['cu'] })).filter(Boolean).filter(e => e.dataset.cal === 'kept');
              window.__blk = blocks[0]; return blocks.length;
            }""")
            assert got == 1, got
            wait_for_js(pg, "window.__blk.querySelectorAll('button').length === 1")
            assert pg.evaluate("window.__blk.querySelector('button').title") == "Open cu.json"
            pg.evaluate("window.__blk.querySelector('button').click()"); pg.wait_for_selector(PANEL)
            assert len(pg.evaluate(PANELS)) == 2
        step("the document a web run kept in OPFS is a button on the node and opens the view", kept)

        PLAN = """(exclude) => { const S = document.querySelector('.flx-list').__flow;
          S.plan.inputs = [{ name: 'r.csv', sha256: '', type: 'report' }, { name: 's.csv', sha256: '', type: 'report' }];
          S.plan.steps = [{ id: 'cu', step: 'quant.curve@1', in: { responses: 'file:r.csv', standards: 'file:s.csv' }, ...(exclude ? { params: { exclude } } : {}) }]; }"""
        PARAMS = "() => document.querySelector('.flx-list').__flow.plan.steps[0].params || null"
        ACT = ".flx-res [data-cal=panel][data-analyte={a}] [data-cal=act]"

        def click_point(a, sample):
            pg.locator(f".flx-res [data-cal=panel][data-analyte={a}] g[data-part=point][data-sample={sample}]").click()

        def read_only():
            pg.evaluate("() => { const S = document.querySelector('.flx-list').__flow; S.plan.steps = []; }")
            pg.evaluate(OPEN, ["cu.json", DOC]); pg.wait_for_selector(PANEL)
            t = pg.locator(".flx-res [data-cal=how]").inner_text()
            assert t == "To exclude a standard by clicking it, open this file from the plan that holds its quant.curve step.", t
            assert pg.locator(".flx-res g[role=button]").count() == 0
            pg.evaluate("document.querySelector('.flx-res g[data-part=point]').dispatchEvent(new MouseEvent('click', { bubbles: true }))")
            assert pg.locator(".flx-res [data-cal=act] *").count() == 0
        step("without the quant.curve step on the page the view is read only and says so", read_only)

        def exclude():
            pg.evaluate(PLAN, None); pg.evaluate(OPEN, ["cu.json", DOC]); pg.wait_for_selector(PANEL)
            assert "(step cu)" in pg.locator(".flx-res [data-cal=how]").inner_text()
            click_point("A", "std3")
            act = pg.locator(ACT.format(a="A"))
            assert act.locator("label").inner_text() == "Why exclude std3 from the line of A? (required)"
            act.locator("[data-cal=exclude]").click()
            assert act.locator("[data-cal=err]").inner_text() == "Reason required."
            assert pg.evaluate(PARAMS) is None, "an empty reason writes nothing"
            act.locator("[data-cal=reason]").fill("a;b"); act.locator("[data-cal=exclude]").click()
            assert "cannot hold a semicolon" in act.locator("[data-cal=err]").inner_text() and pg.evaluate(PARAMS) is None
            act.locator("[data-cal=reason]").fill("  spiked vial "); act.locator("[data-cal=exclude]").click()
            assert pg.evaluate(PARAMS) == {"exclude": "A|std3|spiked vial"}, pg.evaluate(PARAMS)
            t = act.locator("[data-cal=said]").inner_text()
            assert t == "std3 of A is now excluded in the plan (exclude = A|std3|spiked vial); the curve changes at the next run.", t
            # the view never refits: the mark is still a used standard
            assert pg.locator(".flx-res [data-cal=panel][data-analyte=A] g[data-part=point][data-sample=std3]").get_attribute("data-kind") == "used"
            # the row of the standards table opens the same form; a second standard is appended with the same separator as by hand
            pg.locator(".flx-res [data-cal=panel][data-analyte=A] table tbody tr").nth(4).click()
            act.locator("[data-cal=reason]").fill("broken vial"); act.locator("[data-cal=reason]").press("Enter")
            assert pg.evaluate(PARAMS) == {"exclude": "A|std3|spiked vial; A|std5|broken vial"}, pg.evaluate(PARAMS)
        step("clicking a standard or its row asks a reason and writes only analyte|sample|reason into exclude", exclude)

        def restore():
            click_point("A", "std3")
            act = pg.locator(ACT.format(a="A"))
            assert act.locator("p").first.inner_text() == "std3 is excluded from the line of A in the plan (spiked vial)."
            act.locator("[data-cal=restore]").click()
            assert pg.evaluate(PARAMS) == {"exclude": "A|std5|broken vial"}, pg.evaluate(PARAMS)
            click_point("A", "std5"); act.locator("[data-cal=restore]").click()
            assert pg.evaluate(PARAMS) is None, "an empty exclude goes back to the default and leaves the plan"
            # the standard the committed run excluded (B std8) is restored from its plan entry; another analyte's entry stays
            pg.evaluate(PLAN, "B|std8|saturated detector;A|std2|x"); pg.evaluate(OPEN, ["cu.json", DOC]); pg.wait_for_selector(PANEL)
            click_point("B", "std8"); actb = pg.locator(ACT.format(a="B"))
            actb.locator("[data-cal=restore]").click()
            assert pg.evaluate(PARAMS) == {"exclude": "A|std2|x"}, pg.evaluate(PARAMS)
            # a `*` entry holds every analyte: it is named and left to the step's settings
            pg.evaluate(PLAN, "*|std1|blank carry-over"); pg.evaluate(OPEN, ["cu.json", DOC]); pg.wait_for_selector(PANEL)
            focused = pg.locator(".flx-res [data-cal=panel][data-analyte=A] g[data-part=point][data-sample=std1]")
            assert focused.get_attribute("role") == "button" and focused.get_attribute("tabindex") == "0"
            focused.focus(); pg.keyboard.press("Enter")
            t = pg.locator(ACT.format(a="A")).locator("[data-cal=star]").inner_text()
            assert t == "std1 is excluded for every analyte by the entry *|std1|blank carry-over: change it in the settings of the step.", t
            pg.locator(ACT.format(a="A")).locator("[data-cal=cancel]").click()
            assert pg.locator(ACT.format(a="A") + " *").count() == 0 and pg.evaluate(PARAMS) == {"exclude": "*|std1|blank carry-over"}
        step("restoring removes exactly that entry; a * entry is named, not edited; marks work from the keyboard", restore)

        # the integrations table as the result of step `it`; `wire` = the ref of the responses port of `cu` (None: no quant.curve step); `made` = a calibration/1 among the results of `cu`
        TABLE = """async ([text, wire, made, mine]) => { const S = document.querySelector('.flx-list').__flow;
          S.plan.inputs = [{ name: 's.csv', sha256: '', type: 'report' }];
          S.plan.steps = wire ? [{ id: 'cu', step: 'quant.curve@1', in: { responses: wire, standards: 'file:s.csv' } }] : [];
          const it = { type: 'table', label: 'responses.csv', text: async () => text };
          S.results = { it: mine ? [it] : [], cu: made ? [{ type: 'report', label: 'cu.json', text: async () => made }] : [] };
          await FLOW.openResult(it); }"""
        ROWS = ".flx-res [aria-label='Table responses.csv'] tbody tr"
        LINKS = "() => [...document.querySelectorAll(\"" + ROWS + "\")].map(r => { const b = r.querySelector('[data-cal=link]'); return b ? [r.cells[1].textContent, b.dataset.analyte, b.title || b.dataset.tip] : null; })"
        HEADS = "() => [...document.querySelectorAll(\".flx-res [aria-label='Table responses.csv'] thead th\")].map(t => t.textContent).slice(-1)[0]"
        KEEP = """async ([doc]) => { let d = await navigator.storage.getDirectory(); for (const p of ['mzlab', 'flow']) d = await d.getDirectoryHandle(p, { create: true });
          if (doc === null) { await d.removeEntry('cu.json').catch(() => {}); return; } const w = await (await d.getFileHandle('cu.json', { create: true })).createWritable(); await w.write(doc); await w.close(); }"""

        def link():
            pg.evaluate(KEEP, [DOC])
            pg.evaluate(TABLE, [RESP, "it.table", None, True]); pg.wait_for_selector(".flx-res [data-cal=link]", timeout=20000)
            got = pg.evaluate(LINKS)
            assert len(got) == 42 and pg.evaluate(HEADS) == "Calibration line", (len(got), pg.evaluate(HEADS))
            assert [g for g in got if g] == [[n, n, f"Curve of {n} in cu.json"] for _ in range(14) for n in ("A", "B")], got
            assert all(g is None for g in got[2::3]), "the internal standard has no curve, so no link"
            small = pg.evaluate("[...document.querySelectorAll('.flx-res [data-cal=link]')].filter(b => { const r = b.getBoundingClientRect(); return r.width < 24 || r.height < 24; }).length")
            assert small == 0, small
            if AXE:
                pg.add_script_tag(path=AXE)
                v = pg.evaluate("axe.run('.flx-res', {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact]))")
                assert not v, v
            pg.locator(ROWS).nth(4).locator("[data-cal=link]").click()
            wait_for_js(pg, "document.activeElement && document.activeElement.matches('.flx-res [data-cal=panel]')")
            assert pg.evaluate("document.activeElement.dataset.analyte") == "B" and len(pg.evaluate(PANELS)) == 2
            assert pg.evaluate("document.activeElement.getBoundingClientRect().top") < 1000, "the panel is scrolled into view"
            # the document among the results of the step wins over the copy kept in this browser
            one = json.loads(DOC); one["curves"] = one["curves"][:1]
            pg.evaluate(TABLE, [RESP, "it.table", json.dumps(one), True]); pg.wait_for_selector(".flx-res [data-cal=link]")
            assert {g[1] for g in pg.evaluate(LINKS) if g} == {"A"}
            pg.locator(".flx-res [data-cal=link]").first.click()
            wait_for_js(pg, "document.activeElement && document.activeElement.dataset.analyte === 'A'")
            assert len(pg.evaluate(PANELS)) == 1
        step("a row of the table a quant.curve step reads as its responses opens the curve of its analyte, focused", link)

        def no_link():
            pg.evaluate(KEEP, [DOC])
            # a table of another step, a table opened from disk (not a result of the run) and a plan without quant.curve: the table only, no column, no error
            for wire, mine in (("other.table", True), ("it.table", False), (None, True)):
                pg.evaluate(TABLE, [RESP, wire, None, mine]); pg.wait_for_selector(ROWS)
                assert pg.locator(".flx-res [data-cal=link]").count() == 0 and pg.evaluate(HEADS) == "snr", (wire, mine, pg.evaluate(HEADS))
            # the step without its document (no result, nothing kept), and a table without an analyte column
            pg.evaluate(KEEP, [None])
            pg.evaluate(TABLE, [RESP, "it.table", None, True]); pg.wait_for_selector(ROWS)
            assert pg.locator(".flx-res [data-cal=link]").count() == 0 and pg.evaluate(HEADS) == "snr"
            pg.evaluate(TABLE, [RESP.replace("name,", "compound,", 1), "it.table", DOC, True]); pg.wait_for_selector(ROWS)
            assert pg.locator(".flx-res [data-cal=link]").count() == 0 and pg.evaluate(HEADS) == "snr"
        step("without the step, its document or an analyte column there is no link and no error", no_link)

        def access():
            pg.evaluate(OPEN, ["cu.json", DOC]); pg.wait_for_selector(PANEL)
            click_point("A", "std2"); pg.wait_for_selector(".flx-res [data-cal=reason]")  # the form of a clicked standard is checked too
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
