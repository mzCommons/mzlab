"""A timed tour invitation restores focus only when it still owns it."""
# covers: mzlab/web/tour-dopo.js
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from lib import Run, free_port, ready, stage

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_tour_timeout_focus")
    try:
        page = run.page(pw, tour=True, viewport={"width": 1280, "height": 800})
        page.evaluate("localStorage.removeItem('mzlab.tour.lr')")
        stage(page, [Path("mzlab/web/esempi/FullScan-15min.mzML").resolve()])
        page.click("text=Load data")
        ready(page)
        invitation = page.locator("#tour-invito")
        expect(invitation).to_be_visible()
        page.evaluate("TOUR.chiudiInvito()")
        page.clock.install()
        for move_away in (False, True):
            page.evaluate("TOUR.mostraInvito()")
            expect(page.locator("#tour-inv-si")).to_be_focused()
            target = page.locator("#np-set" if move_away else "button[data-help=header]")
            if move_away:
                target.focus()
            page.clock.run_for(31000)
            expect(invitation).to_be_hidden()
            expect(page.locator("#tour-later")).to_be_visible()
            expect(target).to_be_focused()
            page.clock.run_for(11000)
    finally:
        run.close()
