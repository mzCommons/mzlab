"""Draw summary of one molecule: name, formula, mass, [M+H]+ and [M-H]-, precision, copy menu, fragment preview and the cut. Needs the drawing engine .wasm (wasm-feat/grafo), built by the CI jobs: not in e2e-cambiati."""
# covers: mzlab/web/disegno-riepilogo.js, mzlab/web/disegno-taglio.js
from pathlib import Path
from tempfile import TemporaryDirectory

from lib import Run, free_port, sync_playwright, wait_for_js


def molecule(page):
    page.fill("#ex-smi", "Aspirin")
    page.press("#ex-smi", "Enter")
    page.locator("#ds-ions").wait_for(state="visible", timeout=30000)
    assert page.inner_text("#ds-name").lower() == "aspirin"
    assert page.text_content("#ds-formula") == "C9H8O4" and page.locator("#ds-formula sub").count() == 2   # counts are subscripts
    assert page.locator("#ds-unit, #ds-source").count() == 0 and not any(w in page.inner_text("#draw-summary") for w in ("rounded exact", "QQQ", "MS1"))   # no label under the mass, no «QQQ MS1»
    assert page.get_attribute("#ds-mass", "title") and page.locator("#ds-status").is_hidden()   # the unit is the tooltip; «not checked» shows no icon
    assert page.inner_text("#ds-mass") == "180.0423 Da"
    assert [page.inner_text("#ds-" + sign) for sign in ("pos", "neg")] == ["181.0495", "179.0350"]
    # The icon above the tabs says "not checked" until a check ran; the check of the card marks it too.
    assert page.get_attribute("#ds-status", "data-state") == "check"
    page.evaluate("document.querySelector('#chk-run').click()")
    wait_for_js(page, "document.querySelector('#ds-status').dataset.state === 'ok'", 15000)
    assert page.get_attribute("#ds-status", "aria-label") == "No mistakes found in the drawing."
    page.select_option("#ds-precision", "0")
    assert page.inner_text("#ds-mass") == "180 Da" and page.input_value("#lb-dec") == "0"
    page.select_option("#ds-precision", "4")
    page.click("#ds-copy")
    page.locator("#ctx [data-row]").first.wait_for(state="visible")
    assert "SMILES" in page.inner_text("#ctx")
    page.keyboard.press("Escape")
    page.click("#draw-fragments")
    page.evaluate("""() => {
        window.drawTest = document.querySelector('#kframe').contentWindow.ketcher;
        const editor = drawTest.editor;
        editor.selection({bonds: [[...editor.struct().bonds.keys()][0]]});
    }""")
    page.locator("#ds-products strong").first.wait_for(state="visible", timeout=15000)
    assert page.locator("#ds-products strong").count() == 2
    assert page.evaluate("drawTest.editor.struct().atoms.size") == 13
    page.click("#ds-all")
    page.get_by_text("Bond cleavages", exact=True).first.wait_for(state="visible")
    page.keyboard.press("Escape")
    page.click("#draw-structure")
    page.click("#draw-fragments")
    if not page.is_visible("#cut-line"):
        page.click("#cut-card .rq-tg")
    before = page.evaluate("drawTest.editor.struct().bonds.size")
    page.click("#ds-apply", timeout=6000)
    page.wait_for_function("n => drawTest.editor.struct().bonds.size === n - 1", arg=before, timeout=6000)
    page.evaluate("TPDraw.undo()")
    page.wait_for_function("n => drawTest.editor.struct().bonds.size === n", arg=before, timeout=6000)
    page.click("#draw-structure")
    page.evaluate("drawTest.setMolecule('CCO.CC')")
    page.locator("#draw-summary").wait_for(state="hidden")


with sync_playwright() as pw:
    with TemporaryDirectory() as tmp:
        run = Run(port=free_port(), wd=str(Path(tmp) / "wd"))
        try:
            page = run.page(pw, draw_cards=True, touch=False, viewport={"width": 1440, "height": 900})
            page.click("#nav [data-v=draw]")
            wait_for_js(page, "window.TPDraw?.ready() && document.querySelector('#chk-card .rq-tg')", 60000)
            molecule(page)
            assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
            print("OK Draw summary 1440 900")
        finally:
            run.close()
