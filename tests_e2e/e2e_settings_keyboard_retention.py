"""Keyboard-only Settings visits release the closed window without waiting for a pointer press."""
# covers: mzlab/web/settings.js, mzlab/web/lista-file-menu.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port, wait_for_js

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_settings_keyboard_retention")
    try:
        page = run.page(pw)
        wait_for_js(page, "window.qqReady === true && !!window.CLOSABLE", 90000)
        opener = page.locator("#np-set")
        opener.focus()
        for key in ["Escape"] + ["Enter"] * 5:
            page.keyboard.press("Enter")
            close = page.locator("#uip-x")
            expect(close).to_be_visible()
            if key == "Enter":
                close.focus()
            page.keyboard.press(key)
            expect(opener).to_be_focused()
            expect(page.locator("#uipset")).to_have_count(0)
        # Calling top() or using a pointer here would prune the stack and hide the leak.
        assert page.evaluate("CLOSABLE.open.every(v => v.el.id !== 'uipset')")
        # Desktop update checks remove the panel directly. The next press must reopen it.
        panel = page.locator("#uipset")
        opener.press("Enter")
        panel.evaluate("el => el.remove()")
        opener.press("Enter")
        expect(panel).to_be_visible()
        opener.press("Enter")
        expect(panel).to_have_count(0)
        assert page.evaluate("CLOSABLE.open.every(v => v.el.id !== 'uipset')")
    finally:
        run.close()
