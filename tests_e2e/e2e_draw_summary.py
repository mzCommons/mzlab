"""Draw summary of one molecule: name, formula, mass, properties, precision, copy menu, fragment preview and the cut. Needs the drawing engine .wasm (wasm-feat/molkit), built by the CI jobs: not in e2e-cambiati."""
# covers: mzlab/web/disegno-riepilogo.js, mzlab/web/disegno-taglio.js
from pathlib import Path
from tempfile import TemporaryDirectory

from lib import Run, free_port, sync_playwright, wait_for_js


def molecule(page):
    page.fill("#ex-smi", "Aspirin")
    page.press("#ex-smi", "Enter")
    page.locator("#draw-summary").wait_for(state="visible", timeout=30000)
    assert not page.is_visible("#ds-ions")
    assert page.inner_text("#ds-name").lower() == "aspirin"
    assert page.text_content("#ds-formula") == "C9H8O4" and page.locator("#ds-formula sub").count() == 3   # counts are subscripts
    assert page.locator("#ds-unit, #ds-source").count() == 0 and not any(w in page.inner_text("#draw-summary") for w in ("rounded exact", "QQQ", "MS1"))   # no label under the mass, no «QQQ MS1»
    assert page.get_attribute("#ds-mass", "title")
    wait_for_js(page, "document.querySelector('#ds-status').dataset.state === 'ok'", 15000)
    assert page.locator("#ds-status").is_visible()
    assert page.locator("#ds-formula + #ds-status").count() == 1
    assert "Structure checked" not in page.inner_text("#ds-properties")
    assert page.inner_text("#ds-mass") == "180.0423 Da"
    assert page.is_visible("#ds-properties")
    assert page.get_attribute("#ds-status", "title") == page.get_attribute("#ds-status", "aria-label")
    assert page.locator("#anal-card > summary").is_hidden()
    page.locator("#anal-pattern svg").first.wait_for(state="visible", timeout=10000)
    assert page.get_attribute("#ds-status", "aria-label") == "No mistakes found in the drawing."
    assert page.locator("#anal-comp span").count() == 3
    assert "%" in page.inner_text("#anal-comp")
    page.select_option("#ds-precision", "0")
    assert page.inner_text("#ds-mass") == "180 Da" and page.input_value("#lb-dec") == "0"
    page.select_option("#ds-precision", "4")
    page.click("#ds-copy")
    page.locator("#ctx [data-row]").first.wait_for(state="visible")
    assert "SMILES" in page.inner_text("#ctx")
    page.keyboard.press("Escape")
    cutters = page.frame_locator("#kframe").locator("[data-palette]").first
    cutters.press("Enter")
    wait_for_js(page, "!document.querySelector('#cut-grp').hidden", 5000)
    assert not page.is_visible("#cut-grp"), "nothing to say yet: the panel does not move"
    if page.get_attribute("#cut-line", "aria-pressed") == "true":
        cutters.press("Enter")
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
    page.click("#draw-reactivity")
    page.click("#draw-structure")
    assert not page.is_visible("#cut-grp")
    cutters.press("Enter")
    cutters.press("Enter")
    assert not page.is_visible("#cut-line") and not page.is_visible("#cut-mode"), "the options of the tool stay in its menu"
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
