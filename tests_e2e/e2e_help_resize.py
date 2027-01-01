"""About keeps its focused Close button in view across tablet rotations."""
# covers: mzlab/web/help.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_help_resize")
    try:
        page = run.page(pw, viewport={"width": 1440, "height": 900})
        opener = page.locator('button[data-help="header"]')
        popup = page.locator("#helppop")
        close = popup.locator(".x")
        opener.press("Enter")
        expect(close).to_be_focused()
        for width, height in [(1024, 768), (768, 1024), (1280, 720)]:
            page.set_viewport_size({"width": width, "height": height})
            expect(popup).to_be_in_viewport(ratio=1)
            expect(close).to_be_in_viewport(ratio=1)
            expect(close).to_be_focused()
        page.keyboard.press("Escape")
        expect(popup).to_be_hidden()
        expect(opener).to_be_focused()
    finally:
        run.close()
