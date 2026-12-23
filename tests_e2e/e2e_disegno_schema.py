"""Reaction labels are editable KET text. The optional Δm stays a live calculation."""
# covers: mzlab/web/disegno-menu.js, mzlab/web/disegno-schema.js
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *


def open_labels(pg, touch=False):
    pg.evaluate("""() => {
      const d = document.querySelector('#kframe').contentDocument;
      d.body.dispatchEvent(new d.defaultView.MouseEvent('contextmenu',
        {bubbles:true, cancelable:true, clientX:200, clientY:200}));
    }""")
    item = pg.locator("#ctx [data-row=scheme]")
    if touch:
        item.tap()
    else:
        item.focus()
        pg.keyboard.press("Enter")
    dlg = pg.locator("#draw-scheme-dialog")
    dlg.wait_for(state="visible")
    assert dlg.evaluate("d => d.scrollWidth <= d.clientWidth")
    return dlg


r = Run(port=free_port(), wd="/tmp/wd_disegno_schema")
try:
    with sync_playwright() as p:
        pg = r.page(p, draw_cards=True, touch=True, viewport={"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        pg.evaluate("""async () => {
          window._editor = document.querySelector('#kframe').contentWindow.ketcher;
          window._texts = async () => JSON.parse(await _editor.getKet()).root.nodes.filter(n => n.type === 'text');
          await _editor.setMolecule('CCO>>CC(=O)O');
        }""")
        wait_for_js(pg, "_editor.editor.struct().rxnArrows.size === 1")
        pg.evaluate("document.dispatchEvent(new CustomEvent('mzlab-card-open', {detail: document.querySelector('#cut-card')}))")
        pg.click('[data-draw-tool="electrons"]')
        assert pg.evaluate("document.activeElement.id") == "mech-arrow"
        pg.click('[data-draw-tool="captions"]')
        pg.wait_for_selector("#draw-scheme-dialog [name=above]")
        assert pg.locator("#draw-scheme").count() == 1
        pg.keyboard.press("Escape")
        pg.locator("#draw-scheme-dialog").wait_for(state="detached")
        dlg = open_labels(pg)
        assert dlg.locator("[name=above]").evaluate("e => e === document.activeElement")
        pg.keyboard.press("Escape")
        dlg.wait_for(state="detached")
        assert not pg.evaluate("_texts()")
        for width, height in [(1280, 800), (1024, 768), (820, 1180)]:
            pg.set_viewport_size({"width": width, "height": height})
            dlg = open_labels(pg, touch=True)
            for name, value, script in [("above", "H2O", "sub"), ("below", "H+", "super")]:
                field = dlg.locator(f"[name={name}]")
                field.fill(value)
                field.evaluate("f => f.setSelectionRange(1,2)")
                dlg.locator(f"[data-{script}]").tap()
            dlg.locator("[name=delta]").check()
            dlg.locator("[type=submit]").tap()
            wait_for_js(pg, "async () => (await _texts()).length === 2")
            texts = pg.evaluate("_texts()")
            parts = [t["paragraphs"][0]["parts"] for t in texts]
            assert any(any(q.get("subscript") and q["text"] == "2" for q in line) for line in parts), parts
            assert any(any(q.get("superscript") and q["text"] == "+" for q in line) for line in parts), parts
            assert pg.evaluate("_editor.editor.struct().rxnArrows.size === 1")
            wait_for_js(pg, "_editor.editor.render.paper.canvas.querySelector('#mzlab-labels')?.textContent.includes('Δm')")
            assert all("Δm" not in q["text"] for line in parts for q in line)
            pg.evaluate("TPDraw.undo(false)")
            wait_for_js(pg, "async () => !(await _texts()).length")
            assert pg.evaluate("_editor.editor.struct().rxnArrows.size === 1")
        print("Reaction captions, scripts, calculated delta and undo OK")
finally:
    r.close()
r.report()
