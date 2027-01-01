"""Keyboard navigation through the column picker after a results grid redraw, and the menus over the table: they fit their labels and the window, Escape and a press outside close them."""
# covers: flow/lazy/flow-button-grid.js, flow/lazy/flow-button-find.js, mzlab/web/app-flow-results.css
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


def check_menus(page):
    dialog = page.locator("#flow-review")
    # a filter that hides rows gives the Export menu its choice of rows
    page.evaluate("""() => { const m = document.querySelector('.flow-download fieldset'); m.hidden = false;
      m.querySelectorAll('label span').forEach(s => { s.textContent += ' and a longer translated label'; }); }""")
    for name in (".flow-download", ".flow-columns", ".flow-fold"):
        menu = dialog.locator(name)
        summary, panel = menu.locator("summary"), menu.locator("summary + div")
        for width in (1440, 1280, 820, 390):
            page.set_viewport_size({"width": width, "height": 800})
            summary.click()
            page.wait_for_function("name => { const r = document.querySelector(name + '>div').getBoundingClientRect(); return r.width && r.left >= 0 && r.right <= document.documentElement.clientWidth; }", arg=name)
            out = panel.evaluate("""el => { const r = el.getBoundingClientRect(); return [...el.querySelectorAll('label,span,button,input,select')]
              .filter(n => n.getClientRects().length && n.getBoundingClientRect().right > r.right + 1).map(n => n.textContent); }""")
            assert not out, (name, width, out)
            # WebKit gives no focus to a summary pressed with the mouse
            page.evaluate("document.activeElement.blur()")
            page.keyboard.press("Escape")
            expect(menu).to_have_js_property("open", False)
            expect(summary).to_be_focused()
            expect(dialog).to_be_visible()
        page.set_viewport_size({"width": 1280, "height": 800})
        # an Escape in the same task as the press, before the page hears that the menu opened
        summary.evaluate("s => { s.click(); s.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); }")
        expect(menu).to_have_js_property("open", False)
        expect(dialog).to_be_visible()
        summary.click()
        panel.click(position={"x": 2, "y": 2})
        expect(menu).to_have_js_property("open", True)
        dialog.locator(".flow-table tbody td").last.dispatch_event("pointerdown", {"bubbles": True})
        expect(menu).to_have_js_property("open", False)


def check(browser):
    page = browser.new_page(viewport={"width": 1280, "height": 800})
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    serve_reports(page, [], errors, "")
    page.goto("https://example.test/?flow=1")
    page.add_style_tag(url="/app-flow-grid.css")
    page.add_script_tag(url="/place.js")
    page.evaluate("() => { E.files=[{file:'a'}]; document.dispatchEvent(new Event('filelist')); }")
    page.locator("#flow-start").click()
    page.get_by_role("button", name="Start", exact=True).click()
    page.wait_for_function("typeof window.finish === 'function'")
    page.evaluate("window.finish()")
    check_picker(page)
    check_menus(page)
    assert not errors, errors
    page.close()


if __name__ == "__main__":
    with sync_playwright() as pw:
        check(pw.chromium.launch())
        print("OK Flow column picker focus")
