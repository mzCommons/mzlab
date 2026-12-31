"""The dialog of one molecule passes on the gradient and the column text of the method the open files carry, shows them, and a phase set by hand is kept next to them."""
# covers: flow/lazy/flow-button-tp.js, flow/lazy/flow-button-setup-css.js
import sys
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from lib import ROOT, Run, build_feat, free_port, loaded

static = ROOT / "site" / "static"
manifest = static / "wasm-feat" / "manifest.json"
if not (manifest.is_file() and '"feat"' in manifest.read_text(encoding="utf-8")):
    build_feat(static)
sys.path.insert(0, str(ROOT / "tests"))
from test_tp_polymer import chains, write  # noqa: E402

DATA = Path(tempfile.mkdtemp())
write(DATA / "M_t0.mzML", [], 1, 0)
write(DATA / "M_t30.mzML", list(chains().values()), 2, 40)
SPY = """() => { const b = FLOW.batch, was = b.preflight; b.preflight = q => { window.asked = { tp: q.tp }; return was(q); }; }"""
# the route of the method answers from the page, as a file with a method inside does: a HILIC program, 90 %B falling to 40 %B, and the column the file names
METHOD = """() => { const f = window.fetch; window.fetch = (u, o) => String(u).includes("api/metodo")
  ? Promise.resolve(new Response(JSON.stringify({ source: "test", method: { lc: { gradient: [{ t_min: 0, B_pct: 90 }, { t_min: 8, B_pct: 40 }], eluents: [], column: "ACQUITY UPLC BEH Amide 1.7 um Column" } } }), { headers: { "content-type": "application/json" } }))
  : f(u, o); }"""

r = Run(port=free_port(), wd="/tmp/wd_flow_tp_method")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1440, "height": 900})
        pg.set_input_files("#pick", [DATA / "M_t0.mzML", DATA / "M_t30.mzML"])
        pg.wait_for_function("ST.files.length === 2")
        loaded(pg)
        pg.evaluate(METHOD)
        pg.locator("#flow-start").click()
        review = pg.locator("#flow-review")
        expect(review.get_by_role("button", name="Start", exact=True)).to_be_enabled(timeout=60000)
        pg.evaluate(SPY)
        review.locator("#flow-step-files").click()
        review.get_by_role("radio", name="One molecule").check()
        field = review.get_by_role("combobox", name="Molecule to study")
        field.fill("C2H6O")
        field.press("Enter")
        pg.wait_for_function("() => window.asked && window.asked.tp && window.asked.tp.lc_method", timeout=30000)
        g = pg.evaluate("window.asked.tp.lc_method.lc.gradient.map(q => q.B_pct)")
        assert g == [90, 40], g
        line = review.locator(".flow-lc-read")
        expect(line).to_be_visible()
        expect(line).to_have_text("Method gradient: 40 to 90 %B")
        # the column text is shown as the file writes it and passed on; the engine decides nothing from the page
        expect(review.locator(".flow-lc-column")).to_have_text("Method column: ACQUITY UPLC BEH Amide 1.7 um Column")
        assert pg.evaluate("window.asked.tp.lc_method.lc.column") == "ACQUITY UPLC BEH Amide 1.7 um Column"
        # the labels of the group stay on one line each: a word that breaks has more than one line box
        lines = pg.evaluate("""() => [...document.querySelectorAll('#flow-review .flow-lc *')].flatMap(e => [...e.childNodes].filter(n => n.nodeType === 3 && n.textContent.trim()).map(n => {
          const r = document.createRange(); r.selectNodeContents(n); return [n.textContent.trim(), new Set([...r.getClientRects()].map(q => Math.round(q.top))).size]; }))""")
        words = dict(lines)
        assert words.get("Phase") == 1 and words.get("Column") == 1, lines
        review.get_by_label("Phase").select_option("hilic")
        pg.wait_for_function("() => window.asked.tp.phase === 'hilic'")
        assert pg.evaluate("!!window.asked.tp.lc_method"), "the method stays with a phase set by hand"
        print("ok")
finally:
    r.close()
