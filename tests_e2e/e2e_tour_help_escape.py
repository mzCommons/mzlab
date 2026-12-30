"""Escape closes Help before dismissing the first-load tour invitation."""
# covers: mzlab/web/tour-dopo.js, mzlab/web/help.js
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from lib import Run, free_port, ready, stage

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_tour_help_escape")
    try:
        page = run.page(pw, tour=True, viewport={"width": 1280, "height": 800})
        page.evaluate("localStorage.removeItem('mzlab.tour.lr')")
        stage(page, [Path("mzlab/web/esempi/FullScan-15min.mzML").resolve()])
        page.click("text=Load data")
        ready(page)
        invitation = page.locator("#tour-invito")
        expect(invitation).to_be_visible()
        opener = page.locator("button[data-help=header]")
        opener.click()
        expect(page.locator("#uip-tour")).to_be_visible()
        page.keyboard.press("Escape")
        expect(page.locator("#helppop")).to_be_hidden()
        expect(opener).to_be_focused()
        expect(invitation).to_be_visible()
        expect(page.locator("#tour-later")).to_be_hidden()
        page.keyboard.press("Escape")
        expect(invitation).to_be_hidden()
        expect(page.locator("#tour-later")).to_be_visible()
    finally:
        run.close()
