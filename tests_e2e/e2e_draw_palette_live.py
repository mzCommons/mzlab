"""Four menus in the actual Draw canvas, keyboard control and real cut tool."""
# covers: mzlab/web/disegno-barra.js, mzlab/web/disegno-tavolozza.js
from pathlib import Path
from tempfile import TemporaryDirectory
from playwright.sync_api import expect
from lib import Run, free_port, sync_playwright, wait_for_js

with sync_playwright() as pw, TemporaryDirectory() as tmp:
    run = Run(port=free_port(), wd=str(Path(tmp) / "wd"))
    try:
        page = run.page(pw, touch=False, viewport={"width": 1440, "height": 900})
        page.click("#nav [data-v=draw]")
        wait_for_js(page, "window.TPDraw?.ready()", 60000)
        frame = page.frame_locator("#kframe")
        buttons = frame.locator("#tp-bar [data-palette]")
        buttons.first.wait_for(timeout=10000)
        assert buttons.count() == 4
        buttons.first.press("Control+Shift+k")
        assert not page.locator("#pal-in").is_visible()
        for key in ("Control+k", "Meta+k"):
            buttons.first.press(key)
            expect(page.locator("#pal-in")).to_be_focused()
            page.keyboard.press("Escape")
            expect(page.locator("#pal-in")).not_to_be_visible()
        for i in range(4):
            button = buttons.nth(i)
            assert button.is_visible()
            button.press("Alt+ArrowDown")
            menu = frame.locator("#tp-bar [role=menu]:visible")
            assert menu.count() == 1 and menu.get_attribute("id") == button.get_attribute("aria-controls")
            assert menu.evaluate("m => m.getBoundingClientRect().right <= innerWidth + 1")
            page.keyboard.press("Escape")
            assert button.evaluate("b=>b.ownerDocument.activeElement===b")
        charge = frame.locator('#tp-bar [data-tp="charge"]')
        charge.press("ArrowDown")
        expect(charge).to_have_attribute("aria-expanded", "true")
        page.click("#ex-smi")
        expect(charge).to_have_attribute("aria-expanded", "false")
        expect(page.locator("#ex-smi")).to_be_focused()
        for pointer in (False, True):
            charge.press("ArrowDown")
            if pointer:
                buttons.first.click(button="right")
            else:
                buttons.first.press("Alt+ArrowDown")
            expect(buttons.first).to_have_attribute("aria-expanded", "true")
            expect(frame.locator("#tp-bar [role=menu]:visible")).to_have_count(1)
            expect(charge).to_have_attribute("aria-expanded", "false")
            page.keyboard.press("Escape")
            expect(buttons.first).to_be_focused()
        buttons.first.press("Alt+ArrowDown")
        assert buttons.first.get_attribute("aria-expanded") == "true"
        page.click("#ex-smi")
        expect(buttons.first).to_have_attribute("aria-expanded", "false")   # closed right after the press (closable.js), not during it
        assert frame.locator("#tp-bar [role=menu]:visible").count() == 0
        buttons.first.press("Enter")
        wait_for_js(page, "document.querySelector('#cut-line').getAttribute('aria-pressed') === 'true'")
        buttons.first.press("Enter")
        wait_for_js(page, "document.querySelector('#cut-line').getAttribute('aria-pressed') === 'false'")
        buttons.first.press("Alt+ArrowDown")
        frame.get_by_role("menuitem", name="Heterolytic").click()   # a kind of cleavage starts the line with it
        wait_for_js(page, "document.querySelector('#cut-line').getAttribute('aria-pressed') === 'true' && document.querySelector('[name=cut-mode]:checked').value === 'heterolytic'")
        assert not page.is_visible("#cut-mode"), "the options stay in the menu"
        buttons.first.press("Alt+ArrowDown")
        frame.get_by_role("menuitem", name="All cuts").click(timeout=5000)   # the layer of the tool in use lets the click reach the menu above it
        assert not [e for e in run.errs if e[0] == "pageerror"]
        print("OK four Draw menus and cut toggle")
    finally:
        run.close()
