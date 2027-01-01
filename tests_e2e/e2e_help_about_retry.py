"""Info recovers on the same page after a failed module download."""
# covers: mzlab/web/help.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port


with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_help_about_retry")
    try:
        page = run.page(pw, service_workers="block")
        button = page.locator("button[data-help=header]")
        popup = page.locator("#helppop")
        requests = []

        def respond(route):
            requests.append(route.request.url)
            if len(requests) == 1:
                route.abort("internetdisconnected")
            else:
                route.continue_()

        page.route("**/help-about.js*", respond)
        # Hold the focus preload until the activation shares it.
        with page.expect_request("**/help-about.js*"):
            page.evaluate("""() => {
                document.querySelector('button[data-help=header]').focus();
                document.activeElement.click();
            }""")
        expect(page.locator("#askok")).to_be_focused()
        page.keyboard.press("Escape")
        expect(button).to_be_focused()
        button.press("Enter")
        expect(popup.locator(".x")).to_be_focused()
        page.keyboard.press("Escape")
        button.click()
        expect(popup).to_be_visible()
        assert len(requests) == 2, requests
    finally:
        run.close()
