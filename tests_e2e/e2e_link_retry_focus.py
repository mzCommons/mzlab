"""Retry a failed Open link download with Enter, or keep deliberate focus on Cancel."""
# covers: mzlab/web/public-link.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


def check(page):
    page.wait_for_function("!!document.querySelector('#linkpick')?.onclick")
    page.evaluate("""() => {
        window.MZLAB_PUBLIC = {
            list: async () => ({title: 'Synthetic', page: 'https://example.invalid/record',
                runs: [{name: 'demo.mzML', known: true, bytes: 1024, files: []}]}),
            get: () => new Promise((resolve, reject) => {
                window.failFile = () => reject(new Error('File missing (404)'));
            }),
            stop() {}
        };
    }""")
    page.locator("#linkpick").press("Enter")
    page.locator("#pl-in").fill("zenodo:7000001")
    page.keyboard.press("Enter")
    go, cancel = page.locator("#pl-go"), page.locator("#pl-no")
    expect(page.locator("#pl-list input")).to_be_checked()
    expect(go).to_be_focused()
    for retry in (False, True):
        page.keyboard.press("Enter")
        expect(go).to_be_disabled()
        if retry:
            cancel.focus()
        page.evaluate("failFile()")
        expect(page.locator("#pl-msg.bad")).to_contain_text("File missing (404)")
        expect(page.locator("#publinkdlg")).to_be_visible()
        expect(go).to_be_enabled()
        expect(cancel if retry else go).to_be_focused()


with sync_playwright() as pw:
    for theme in ("light", "dark"):
        run = Run(port=free_port(), wd="/tmp/wd_public_link_retry")
        try:
            check(run.page(pw, color_scheme=theme, viewport={"width": 1440, "height": 900}))
            print("OK link retry", theme)
        finally:
            run.close()
