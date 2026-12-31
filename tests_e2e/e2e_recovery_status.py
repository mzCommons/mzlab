"""Desktop recovery must not leave later confirmations outside a live region."""
# covers: mzlab/web/view-back.js, mzlab/web/explore.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port

with sync_playwright() as pw:
    for recovered_first in (True, False):
        run = Run(port=free_port(), wd="/tmp/wd_recovery_toast")
        try:
            page = run.page(pw, viewport={"width": 1280, "height": 800})
            page.wait_for_function("!!window.toast && !!window.avvisoAuto")
            if not recovered_first:
                page.evaluate("toast('Initial confirmation')")
            assert page.evaluate("""async () => {
                const m = await import('./static/view-back.js');
                return m.mount({core: {invoke: async command => command === 'view_back'}});
            }""")
            host = page.locator("#toast-container")
            expect(host).to_have_count(1)
            expect(host).to_have_attribute("role", "status")
            expect(host).to_have_attribute("aria-live", "polite")
            expect(host.locator('[role=status]')).to_have_count(0)
            host.locator(".x").press("Enter")
            page.evaluate("toast('Confirmation after recovery')")
            expect(page.get_by_role("status").filter(has_text="Confirmation after recovery")).to_be_visible()
            print("OK recovery notice first", recovered_first)
        finally:
            run.close()
