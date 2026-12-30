"""A sample warning keeps later confirmations in a polite live region."""
# covers: mzlab/web/samples.js, mzlab/web/explore.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


with sync_playwright() as pw:
    for warning_first in (True, False):
        run = Run(port=free_port(), wd="/tmp/wd_toast_live")
        try:
            page = run.page(pw)
            host = page.locator("#toast-container")
            expect(host).to_have_count(0)
            if not warning_first:
                page.evaluate("toast('Ready')")
            page.evaluate("sampleFileWarning('load.unit.none', ['std_10nM.mzML'])")
            warning = host.get_by_role("alert")
            expect(warning).to_contain_text("std_10nM.mzML")
            warning.get_by_role("button").press("Enter")
            expect(warning).to_have_count(0)
            page.evaluate("toast('Copied')")
            expect(host).to_have_attribute("role", "status")
            expect(host).to_have_attribute("aria-live", "polite")
            expect(host.get_by_text("Copied", exact=True)).to_be_visible()
        finally:
            run.close()
