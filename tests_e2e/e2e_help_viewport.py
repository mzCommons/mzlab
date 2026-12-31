"""Palette help fits a short window and scrolls without dismissing the topic."""
# covers: mzlab/web/help.js, mzlab/web/app-cards.css
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_help_viewport")
    try:
        page = run.page(pw, viewport={"width": 640, "height": 360})
        opener = page.locator('button[data-help="header"]')
        opener.focus()
        page.keyboard.press("Control+k")
        page.fill("#pal-in", "how to convert to mzML")
        expect(page.locator("#pal-l li[role=option]").first).to_contain_text("Converting to mzML")
        page.keyboard.press("Enter")
        topic = page.locator("#helppop")
        expect(topic).to_be_in_viewport(ratio=1)
        expect(topic.locator(".x")).to_be_focused()
        page.keyboard.press("PageDown")
        page.wait_for_function("document.querySelector('#helppop').scrollTop > 0")
        expect(topic.locator("li").last).to_be_in_viewport(ratio=1)
        page.keyboard.press("Escape")
        expect(topic).to_be_hidden()
        expect(opener).to_be_focused()

        opener.press("Enter")
        expect(topic.locator(".x")).to_be_focused()
        page.keyboard.press("Tab")
        expect(topic.locator(".logo")).to_be_focused()
        topic.locator(".ifoot a").press("Tab")
        # Crossing the browser chrome can take an extra Tab before focus returns to the page.
        if not page.evaluate("document.hasFocus()"):
            page.keyboard.press("Tab")
        expect(topic).to_be_hidden()
        expect(opener).not_to_be_focused()
        expect(page.locator(":focus")).to_be_in_viewport()
    finally:
        run.close()
