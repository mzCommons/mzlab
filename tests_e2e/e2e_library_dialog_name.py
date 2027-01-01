"""The spectral libraries dialog is named by its visible title, including on reopen."""
# covers: mzlab/web/libreria-corpo.js
from lib import Run, free_port, sync_playwright
from playwright.sync_api import expect

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_library_dialog_name")
    try:
        page = run.page(pw, flow_hidden=True)
        dialog = page.locator("#libdlg")
        for _ in range(2):
            page.evaluate("LIB.open()")
            expect(dialog).to_be_visible()
            title = dialog.locator(".top h3").inner_text().strip()
            assert title
            expect(dialog).to_have_accessible_name(title)
            page.keyboard.press("Escape")
            expect(dialog).to_be_hidden()
    finally:
        run.close()
