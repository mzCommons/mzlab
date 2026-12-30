"""Target list review (issue #5718): a CSV dropped on the Known contaminants panel is checked by the engine (RT unit, polarity, adduct, charge, row ids), the rows are
walked with the arrow keys, A / U / R set a reversible decision (kept apart from any confidence level), the decisions are saved on this device and the exported CSV loads back.
A quick run of arrow presses ends on the last row only: no XIC of the rows passed over is left. Synthetic targets only.
Needs the built site (python3 tools/build_site.py). Run from the repo root: python3 tests_e2e/e2e_target_review.py"""
# covers: mzlab/web/target-review
import sys, os, pathlib; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
CSV = ("id,name,formula,rt (min),polarity,adduct\n"
       "T1,Alpha,C8H10N4O2,2.5,+,[M+H]+\n"
       "T2,Beta,C8H14ClN5,180,+,\n"
       "T3,Gamma,C6H6O,5,-,[M+H]+\n"
       "T4,Delta,C6H12O6,1.2,-,\n"
       "T5,Epsilon,C6H6,300,+,\n"
       "T6,Zeta,C9H8O4,4.4,+,\n")
r = Run(port=8830 + 140, wd="/tmp/wd_target_review")
wd = pathlib.Path("/tmp/wd_target_review"); wd.mkdir(exist_ok=True)
src = wd / "targets.csv"; src.write_text(CSV)
rows = "dialog[open] tbody tr"
cells = lambda pg: pg.evaluate("[...document.querySelectorAll('dialog[open] tbody tr')].map(t => [...t.children].map(c => c.textContent))")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def assignments():
            pg.evaluate("LISTE.open({})")
            btn = pg.locator("#lst-check-btn")
            btn.click()
            dlg = pg.locator("dialog[open]").filter(has=pg.locator("[data-check]"))
            table = "name;formula;ion;measured mz;RT\n<a>;C2H6O;[M+H]+;47,049141;1\nB;C2H6O;[M+H]+;47,049141;1"
            inp = dlg.locator("textarea")
            inp.fill(table)
            dlg.locator("[data-check]").click()
            dlg.locator("tbody tr").nth(1).wait_for()
            assert "No findings" in dlg.locator("tbody tr").first.inner_text()
            assert "line 2" in dlg.locator("tbody tr").last.inner_text()
            assert not dlg.locator("tbody a").count()
            with pg.expect_download() as download:
                dlg.locator("[data-save]").click()
            import json
            report = json.loads(download.value.path().read_text())
            assert report["rows"][1]["duplicate_line"] == 2
            assert report["rows"][0]["cells"][0] == "<a>"
            inp.fill("changed")
            assert not dlg.locator("[data-save]").is_visible()
            dlg.locator("input").set_input_files({"name": "sample.csv", "mimeType": "text/csv", "buffer": table.encode()})
            dlg.locator("[data-check]").click()
            dlg.locator("tbody tr").nth(1).wait_for()
            assert inp.input_value() == table
            pg.keyboard.press("Escape")
            dlg.wait_for(state="detached")
            assert btn.evaluate("el => document.activeElement === el")
        step("assignment checks accept pasted and uploaded tables and export the original cells", assignments)
        def open_review():
            pg.evaluate("LISTE.open({})"); pg.wait_for_selector("#lst-review-btn", timeout=15000)
            pg.set_input_files("#lst-review-file", str(src)); pg.wait_for_selector(rows, timeout=20000)
        step("the CSV opens in the review window", open_review)
        def checked():
            t = cells(pg); assert [x[0] for x in t] == ["T1", "T2", "T4", "T6"], t
            assert t[0][2] == "195.0876" and t[2][4] == "−" and t[2][5] == "[M-H]-", t       # derived after the checks, [M-H]- for a negative row
            assert pg.locator("dialog[open] details[data-bad] li").count() == 2, "the two wrong rows are listed"
            txt = pg.evaluate("document.querySelector('dialog[open] details[data-bad]').textContent"); assert "T3" in txt and "T5" in txt and "Line 4" in txt, txt
        step("rows are checked before m/z is derived and wrong rows are listed with their id", checked)
        pg.evaluate("window.__xicOrig = window.xicDirect; window.__xic = []; window.xicDirect = (mz) => { window.__xic.push(mz); return null; }")
        def keys():
            pg.focus(rows + ":first-child"); pg.keyboard.press("ArrowDown"); pg.keyboard.press("a")
            assert cells(pg)[1][6] == "Accepted", cells(pg)
            pg.keyboard.press("a"); assert cells(pg)[1][6] == "–", "the same key takes the call back"
            pg.keyboard.press("u"); pg.keyboard.press("ArrowDown"); pg.keyboard.press("r")
            assert [c[6] for c in cells(pg)] == ["–", "Uncertain", "Rejected", "–"], cells(pg)
            pg.keyboard.press("Control+z"); assert cells(pg)[2][6] == "–", "undo"
            pg.keyboard.press("r")
        step("arrows move, A / U / R decide, the same key and Ctrl+Z take it back", keys)
        def stale():
            pg.evaluate("window.__xic.length = 0")
            for _ in range(3): pg.keyboard.press("ArrowUp")
            for _ in range(3): pg.keyboard.press("ArrowDown")
            wait_for_js(pg, "!document.querySelector('dialog[open] [data-ctx]').textContent.startsWith('Loading')")
            got = pg.evaluate("window.__xic"); assert len(got) == 1 and abs(got[0] - 181.04954) < 1e-3, got       # one XIC, the one of the last row
        step("fast navigation draws only the row it stops on", stale)
        def saved():
            pg.click("dialog[open] [data-close]"); pg.evaluate("document.querySelectorAll('dialog[open]').forEach(d => d.close())")
            pg.evaluate("LISTE.open({})"); pg.wait_for_selector("#lst-review-btn", timeout=15000)
            pg.set_input_files("#lst-review-file", str(src)); pg.wait_for_selector(rows, timeout=20000)
            d = [c[6] for c in cells(pg)]; assert d == ["–", "Uncertain", "Rejected", "–"], d
        step("decisions are saved on this device and come back", saved)
        def roundtrip():
            with pg.expect_download() as dl: pg.click("dialog[open] [data-export]")
            out = wd / "export.csv"; dl.value.save_as(str(out)); t = out.read_text()
            assert t.startswith("# mzlab target-review/1") and "T2,Beta" in t and ",uncertain," in t, t
            pg.evaluate("Object.keys(localStorage).filter(k => k.includes('target.review')).forEach(k => localStorage.removeItem(k))"); pg.evaluate("document.querySelectorAll('dialog[open]').forEach(d => d.close())")
            pg.evaluate("LISTE.open({})"); pg.wait_for_selector("#lst-review-btn", timeout=15000)
            pg.set_input_files("#lst-review-file", str(out)); pg.wait_for_selector(rows, timeout=20000)
            d = [c[6] for c in cells(pg)]; assert d == ["–", "Uncertain", "Rejected", "–"], d
            assert [c[0] for c in cells(pg)] == ["T1", "T2", "T4", "T6"], cells(pg)
        step("the exported table loads back with ids and decisions", roundtrip)
        def fits():
            pg.evaluate("document.querySelectorAll('dialog[open]').forEach(d => d.close())")
            pg.evaluate("LISTE.open({})"); pg.wait_for_selector("#lst-review-btn", timeout=15000)
            pg.set_input_files("#lst-review-file", str(src)); pg.wait_for_selector(rows, timeout=20000)
            for w, h in ((1280, 800), (1440, 900), (1024, 768), (768, 1024)):     # desktop, tablet landscape and portrait
                pg.set_viewport_size({"width": w, "height": h}); frames(pg)
                box = pg.evaluate("(() => { const d = document.querySelector('dialog[open]:has(tbody)'), b = d.getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom, d.scrollWidth - d.clientWidth]; })()")
                assert box[0] >= 0 and box[2] <= w and box[3] <= h and box[4] <= 0, (w, h, box)
                pg.screenshot(path="/tmp/review-%d.png" % w)
        step("the window fits desktop and tablet sizes without sideways scroll", fits)
        def blank_follows():
            import numpy as np
            sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
            D = wd / "files"; D.mkdir(exist_ok=True)
            for i, n in enumerate(["Sample", "Blank-A", "Blank-B"]): ds.full_scan(D / (n + ".mzML"), [0, 60, 90][i], np.random.default_rng(80 + i))
            pg.evaluate("document.querySelectorAll('dialog[open]').forEach(d => d.close()); window.xicDirect = window.__xicOrig")
            pg.set_viewport_size({"width": 1280, "height": 900})
            pg.set_input_files("#pick", [str(D / (n + ".mzML")) for n in ("Sample", "Blank-A", "Blank-B")])
            pg.wait_for_function("E.files.length >= 3 && E.pending.length === 0", timeout=180000)
            pg.evaluate("E.files.forEach(f => { if (f.label.startsWith('Blank')) f.role = 'blank'; f.vis = true; }); syncBrowse()")
            (wd / "one.csv").write_text("id,name,mz,rt_min\nX1,One,364.4,14.3\nX2,Two,365.4,14.3\n")
            pg.evaluate("LISTE.open({})"); pg.wait_for_selector("#lst-review-btn", timeout=15000)
            pg.set_input_files("#lst-review-file", str(wd / "one.csv")); pg.wait_for_selector(rows, timeout=20000)
            pg.wait_for_function("E.panels.some(p => p.type === 'xic' && p.traces.length === 1)", timeout=30000)
            BL = "(() => { const p = E.panels.find(q => q.type === 'xic'); return p ? JSON.stringify(E.files.filter(f => f.role === 'blank' && !(p.hid || {})['x|' + f.k + '|' + p.traces[0].mz]).map(f => f.label)) : ''; })()"
            wait_for_js(pg, BL + " === '[\"Blank-A\"]'")
            pg.focus(rows + ":first-child"); pg.keyboard.press("b")
            wait_for_js(pg, BL + " === '[\"Blank-B\"]'")
            pg.keyboard.press("b")
            wait_for_js(pg, BL + " === '[]'")
            pg.keyboard.press("ArrowDown")
            wait_for_js(pg, "(() => { const x = E.panels.filter(p => p.type === 'xic'); return x.length === 1 && x[0].traces[0].mz > 365; })()")
        step("the blank overlay and the XIC follow the arrow keys, B changes the blank", blank_follows)
        def ms2_follows():
            import numpy as np
            sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
            ds.ms2(wd / "files" / "Prod-ms2.mzML", np.random.default_rng(90))
            pg.evaluate("document.querySelectorAll('dialog[open]').forEach(d => d.close())")
            pg.set_input_files("#pick", [str(wd / "files" / "Prod-ms2.mzML")])
            pg.wait_for_function("E.files.some(f => f.label.startsWith('Prod-ms2')) && E.pending.length === 0", timeout=180000)
            pg.evaluate("E.files.forEach(f => { f.vis = true; }); syncBrowse()")
            (wd / "m.csv").write_text("id,name,mz,rt_min\nM1,Prod,229.1,7.07\n")
            pg.evaluate("LISTE.open({})"); pg.wait_for_selector("#lst-review-btn", timeout=15000)
            pg.set_input_files("#lst-review-file", str(wd / "m.csv")); pg.wait_for_selector(rows, timeout=20000)
            pg.wait_for_function("(() => { const p = E.panels.find(q => q.type === 'spec' && q.level === 2); const d = p && p._a && p._a.data && p._a.data[0] && p._a.data[0].d; return !!(d && d.mz && d.mz.length); })()", timeout=60000)
            assert "MS2:" in pg.inner_text("dialog[open] [data-ctx]"), pg.inner_text("dialog[open] [data-ctx]")
            pg.focus(rows + ":first-child"); pg.keyboard.press("a")
            with pg.expect_download() as dl: pg.click("dialog[open] [data-export]")
            out = wd / "ms2-export.csv"; dl.value.save_as(str(out)); t = out.read_text()
            row = [l for l in t.splitlines() if l.startswith("M1,")][0]
            assert "Prod-ms2" in row and ",accepted," in row, row
        step("the MS2 of the row is drawn and the export names its file", ms2_follows)
finally:
    r.close()
for s in steps: print("  ", s)
r.report()
