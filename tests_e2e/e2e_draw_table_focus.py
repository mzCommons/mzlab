"""Drawing must scroll the focused Data table button clear of the sticky footer."""
# covers: mzlab/web/app-data-toolbar.css
from tempfile import mkdtemp
from lib import Run, free_port, sync_playwright, wait_for_js


with sync_playwright() as pw:
    run = Run(port=free_port(), wd=mkdtemp())
    try:
        page = run.page(pw, touch=True, viewport={"width": 820, "height": 1180})
        page.tap("#nav [data-v=draw]")
        wait_for_js(page, "window.TPDraw?.ready() && document.querySelector('#v-draw.noside')", 60000)
        page.evaluate("document.querySelector('#kframe').contentWindow.ketcher.setMolecule('CCO')")
        page.tap("#sb-toggle")
        page.locator("#anal-table").wait_for(state="visible")
        page.set_viewport_size({"width": 1280, "height": 800})
        page.focus("#draw-structure")
        for _ in range(12):
            page.keyboard.press("Tab")
            if page.locator("#anal-table:focus").count():
                break
        assert page.locator("#anal-table:focus").count(), "Data table must receive keyboard focus"
        table = page.locator("#anal-table").bounding_box()
        footer = page.locator("#draw-footer").bounding_box()
        assert table["y"] + table["height"] + 2 <= footer["y"], (table, footer)
        assert not [e for e in run.errs if e[0] == "pageerror"]
    finally:
        run.close()
