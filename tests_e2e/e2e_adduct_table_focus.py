"""Focus follows the adduct controls across the deferred polarity refresh."""
# covers: mzlab/web/calc-qui-ui.js
from lib import Run, free_port, sync_playwright
from playwright.sync_api import expect

with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_adduct_table_focus")
    try:
        page = run.page(pw, flow_hidden=True)
        page.click("#stbar [data-cmd=addloss]")
        table = page.locator("#sb-panel-adducts .cadt").first
        expect(table).to_contain_text("[M+H]+")
        minus = page.locator("#al-ctl [data-p='-1']")
        for selector, negative in (("#sb-panel-adducts .cadd-more:not(.cq-all)", True), ("#sb-panel-adducts .cadd-wrap", False), ("#calcin", True)):
            # Move focus before the deferred update even on a busy test runner.
            minus.evaluate("""(el, sel) => el.addEventListener('click', () =>
                document.querySelector(sel).focus(), {once: true})""", selector)
            minus.press("Space")
            if negative:
                expect(table).to_contain_text("[M-H]-")
            else:
                expect(table).not_to_contain_text("[M-H]-")
            expect(page.locator(selector)).to_be_focused()
    finally:
        run.close()
