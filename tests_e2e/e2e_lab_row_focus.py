"""My lab keeps keyboard focus in the table as rows are added and removed."""
# covers: mzlab/web/liste-lab.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


with sync_playwright() as pw:
    for width, height in [(1280, 800), (820, 1180)]:
        run = Run(port=free_port(), wd="/tmp/wd_library_lab_focus")
        try:
            page = run.page(pw, touch=width < 1000, viewport={"width": width, "height": height})
            page.evaluate("LIB.open()")
            page.click("#lib-tab-cont")
            lab = page.locator("#lib-cont #lst-lab")
            lab.locator("summary").click()
            add = lab.locator("#lab-add")
            masses = lab.locator('[data-c="mz"]')
            remove = lab.locator("[data-del]")
            for i in range(3):
                add.press("Enter")
                expect(masses).to_have_count(i + 1)
                expect(masses.nth(i)).to_be_focused()
                page.keyboard.press("Tab")
                expect(lab.locator('[data-c="name"]').nth(i)).to_be_focused()

            # Removing the middle row moves to its successor, then back to the last row.
            for remaining in (2, 1):
                remove.nth(1).press("Enter")
                expect(masses).to_have_count(remaining)
                expect(masses.last).to_be_focused()
            remove.first.press("Enter")
            expect(masses).to_have_count(0)
            expect(add).to_be_focused()
        finally:
            run.close()
