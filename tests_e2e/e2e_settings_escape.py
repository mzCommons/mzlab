"""Escape cancels Forget everything before it closes Settings, just like Cancel."""
# covers: mzlab/web/settings.js
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port

run = Run(port=free_port(), wd="/tmp/wd_settings_cancel")
try:
    with sync_playwright() as pw:
        page = run.page(pw, touch=True)
        gear = page.locator("#np-set")
        settings = page.locator("#uipset")
        wipe = page.locator("#uip-wipe")
        confirm = page.locator("#askdlg")
        for theme in ("light", "dark"):
            page.evaluate("theme => document.documentElement.dataset.theme = theme", theme)
            for width, height in ((1280, 800), (1440, 900), (820, 1180), (1180, 820)):
                page.set_viewport_size({"width": width, "height": height})
                if width < 1280:
                    gear.tap()
                else:
                    gear.press("Enter")
                for action in ("Cancel", "Escape"):
                    wipe.press("Enter")
                    expect(confirm).to_be_visible()
                    if action == "Cancel":
                        confirm.locator("#askno").press("Enter")
                    else:
                        page.keyboard.press("Escape")
                    expect(confirm).to_be_hidden()
                    expect(settings).to_be_visible()
                    expect(wipe).to_be_focused()
                page.keyboard.press("Escape")
                expect(settings).to_be_hidden()
                expect(gear).to_be_focused()
                print("OK Settings cancel", theme, width)
finally:
    run.close()
