"""Keyboard over menus and windows: the Flow tab says its key, the download menu opens by its button, Esc takes back one layer at a time and a library match is chosen with keys."""
# covers: mzlab/web/tooltip.js, mzlab/web/explore.js, mzlab/web/settings.js, mzlab/web/tour-dopo.js, mzlab/web/libreria-corpo.js
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from lib import Run, free_port, open_first, stage

MSP = "".join(f"Name: {n}\nPrecursorMZ: 400\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 3\n110 100\n120 200\n{p} 300\n\n"
              for n, p in (("First", 130), ("Second", 131), ("Third", 132)))

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_keyboard_menus")
    try:
        page = run.page(pw, tour=True, viewport={"width": 1280, "height": 800})
        page.evaluate("localStorage.removeItem('mzlab.tour.lr')")
        stage(page, [Path("mzlab/web/esempi/FullScan-15min.mzML").resolve()])
        open_first(page)
        invitation = page.locator("#tour-invito")
        expect(invitation).to_be_visible()

        # one Esc closes Help only: the invitation stays
        help_button = page.locator("button.hq[data-help=header]")
        help_button.focus()
        page.keyboard.press("Enter")
        expect(page.locator("#helppop")).to_be_visible()
        page.keyboard.press("Escape")
        expect(page.locator("#helppop")).to_be_hidden()
        expect(invitation).to_be_visible()
        expect(help_button).to_be_focused()
        page.evaluate("TOUR.chiudiInvito()")
        print("  ", ("Esc over Help keeps the tour invitation", "ok"))

        # every navigation tab names its key
        for view in ("data", "flow", "draw"):
            page.mouse.move(600, 600)
            page.hover(f'#nav [data-v="{view}"]')
            expect(page.locator("kbd:visible")).to_have_count(1)
        print("  ", ("the three tabs show a key", "ok"))

        # the download menu opened by Enter sits by its button, and Esc gives the button the focus back
        page.mouse.move(600, 600)
        button = page.locator('.pnl.chrom [data-a="dl"]:visible, #pbar [data-a="dl"]:visible').first
        button.focus()
        page.keyboard.press("Enter")
        menu = page.locator("#ctx")
        expect(menu).to_be_visible()
        b, m = button.bounding_box(), menu.bounding_box()
        assert abs(m["y"] - (b["y"] + b["height"])) < 8 or abs(b["y"] - (m["y"] + m["height"])) < 8, (b, m)
        assert m["x"] <= b["x"] + b["width"] and m["x"] + m["width"] >= b["x"], (b, m)
        page.keyboard.press("Escape")
        expect(menu).to_be_hidden()
        expect(button).to_be_focused()
        print("  ", ("the chart export menu opens by its button", "ok"))

        # Esc on the confirmation of Forget everything leaves Settings open
        page.locator("#np-set").click()
        page.locator("#uip-wipe").focus()
        page.keyboard.press("Enter")
        expect(page.locator("#askdlg")).to_be_visible()
        page.keyboard.press("Escape")
        expect(page.locator("#askdlg")).to_be_hidden()
        expect(page.locator("#uipset")).to_be_visible()
        expect(page.locator("#uip-wipe")).to_be_focused()
        page.keyboard.press("Escape")
        expect(page.locator("#uipset")).to_be_hidden()
        print("  ", ("Esc cancels the confirmation, then closes Settings", "ok"))

        # a library match is reached with Tab and chosen with the keys
        page.evaluate("LIB.open()")
        page.set_input_files("#lib-file", {"name": "demo.msp", "mimeType": "text/plain", "buffer": MSP.encode()})
        page.wait_for_selector("#lib-list [data-rm]")
        page.locator("#lib-x").click()
        page.evaluate("""LIB.searchFrom({_a: {data: [{f: {label: 'Demo', instrument: 'QTRAP', polarity: 'positive'},
            d: {mz: [110, 120, 130], y: [100, 200, 300], prec: 400}}]}})""")
        rows = page.locator("#libres tr.row")
        expect(rows).to_have_count(3)
        page.locator("#lr-xlsx").focus()
        for _ in range(8):
            page.keyboard.press("Tab")
            if page.evaluate("!!document.activeElement.closest('#libres tr.row')"):
                break
        expect(rows.nth(0)).to_be_focused()
        page.keyboard.press("ArrowDown")
        expect(rows.nth(1)).to_be_focused()
        expect(rows.nth(1)).to_have_attribute("aria-current", "true")
        expect(page.locator("#libres .sr-only")).to_contain_text(rows.nth(1).locator("td").nth(1).inner_text())
        page.keyboard.press("Tab")
        page.keyboard.press("Enter")
        expect(rows.nth(2)).to_have_attribute("aria-current", "true")
        expect(page.locator("#libres tr[aria-current]")).to_have_count(1)
        print("  ", ("library matches work from the keyboard", "ok"))
    finally:
        run.close()
