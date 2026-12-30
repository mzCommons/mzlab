"""Removing a library announces the new count without taking focus from another control."""
# covers: mzlab/web/libreria-corpo.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


def library(name):
    return {"name": name, "mimeType": "text/plain",
            "buffer": b"Name: Synthetic\nPrecursorMZ: 200\nNum Peaks: 3\n10 20\n30 40\n50 60\n\n"}


with sync_playwright() as pw:
    for width, height in [(1440, 900), (820, 1180)]:
        run = Run(port=free_port(), wd="/tmp/wd_library_remove")
        try:
            page = run.page(pw, touch=width < 1000, viewport={"width": width, "height": height})
            page.evaluate("LIB.open()")
            listing = page.locator("#lib-list")
            expect(listing).to_contain_text("None yet", timeout=30000)
            page.set_input_files("#lib-file", [library("demo.msp")])
            remove = listing.locator("[data-rm]")
            expect(remove).to_have_count(1, timeout=30000)
            status = page.locator("#lib-st")
            expect(status).to_contain_text("demo.msp")
            remove.focus()
            page.keyboard.press("Enter")
            expect(listing).to_contain_text("None yet")
            expect(page.locator("#lib-pick")).to_be_focused()
            expect(status.get_by_role("status")).to_have_text("0 libraries")
            expect(status).not_to_contain_text("demo.msp")

            page.set_input_files("#lib-file", [library("first.msp"), library("second.msp")])
            expect(remove).to_have_count(2, timeout=30000)
            remove.first.focus()
            page.keyboard.press("Enter")
            other = page.locator("#lib-pickdir")
            other.focus()
            expect(remove).to_have_count(1)
            expect(status.get_by_role("status")).to_have_text("1 library")
            expect(other).to_be_focused()
        finally:
            run.close()
