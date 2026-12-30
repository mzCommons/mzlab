"""Keyboard navigation through the column picker after a results grid redraw."""
# covers: flow/lazy/flow-button-grid.js
from e2e_flow_button import expect, sync_playwright
from e2e_flow_button_reports import serve_reports


def check_picker(page):
    dialog = page.locator("#flow-review")
    dialog.get_by_text("All (101)", exact=True).press("Enter")
    picker = dialog.locator(".flow-columns")
    summary = picker.locator("summary")
    summary.press("Enter")
    page.keyboard.press("Tab")
    page.keyboard.press("Tab")
    level = picker.get_by_role("checkbox", name="Level", exact=True)
    expect(level).to_be_focused()
    header = dialog.locator("th").filter(has_text="Level")
    expect(header).to_have_count(1)
    for visible in (False, True):
        page.keyboard.press("Space")
        expect(header).to_have_count(int(visible))
        expect(level).to_be_checked(checked=visible)
        expect(level).to_be_focused()
    page.keyboard.press("Tab")
    expect(picker.get_by_role("checkbox").nth(2)).to_be_focused()
    page.keyboard.press("Escape")
    expect(level).to_be_hidden()
    expect(summary).to_be_focused()


def check(browser):
    page = browser.new_page(viewport={"width": 1280, "height": 800})
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], errors, "")
    page.goto("https://example.test/?flow=1")
    page.add_style_tag(url="/app-flow-grid.css")
    page.evaluate("() => { E.files=[{file:'a'}]; document.dispatchEvent(new Event('filelist')); }")
    page.locator("#flow-start").click()
    page.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    check_picker(page)
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch())
        print("OK Flow column picker focus")
