"""Draw keeps two analysis tabs when a canvas command opens its controls."""
# covers: mzlab/web/disegno-contesto.js, mzlab/web/draw.js
from tempfile import TemporaryDirectory
from playwright.sync_api import expect
from lib import Run, free_port, sync_playwright, wait_for_js


def rotate_with_focus(page, tabs):
    landscape = {"width": 1180, "height": 820}
    portrait = {"width": 820, "height": 1180}
    toggle = page.locator("#sb-toggle")
    for key, index in [("End", 1), ("Home", 0)]:
        page.set_viewport_size(landscape)
        tabs.nth(1-index).tap()
        page.keyboard.press(key)
        tab = tabs.nth(index)
        expect(tab).to_be_focused()
        page.set_viewport_size(portrait)
        expect(tab).to_be_hidden()
        expect(toggle).to_be_focused()
        page.keyboard.press("Enter")
        expect(tab).to_be_visible()
        expect(tab).to_have_attribute("aria-selected", "true")

    page.set_viewport_size(landscape)
    nav = page.locator("#nav [data-v=draw]")
    nav.focus()
    page.set_viewport_size(portrait)
    expect(tabs.first).to_be_hidden()
    expect(nav).to_be_focused()


def check(pw, width, height):
    with TemporaryDirectory() as tmp:
        run = Run(port=free_port(), wd=tmp + "/wd")
        try:
            page = run.page(pw, draw_cards=True, touch=width == 820,
                            viewport={"width": width, "height": height})
            page.click("#nav [data-v=draw]")
            wait_for_js(page, "window.TPDraw?.ready() && document.querySelector('#chk-card .rq-tg')", 60000)
            if width == 820:
                wait_for_js(page, "document.querySelector('#v-draw').classList.contains('noside')")
                page.click("#sb-toggle")
            tabs = page.locator("#draw-sections [role=tab]")
            assert tabs.count() == 2
            assert tabs.evaluate_all("ts=>ts.every(t=>t.getBoundingClientRect().bottom<=innerHeight)")
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            for key, index in [("End", 1), ("ArrowRight", 0), ("ArrowLeft", 1), ("Home", 0)]:
                tabs.nth(1-index).press(key)
                assert tabs.nth(index).get_attribute("aria-selected") == "true"
                assert page.locator("#fk-grp").is_visible() == bool(index)
            tools = page.frame_locator("#kframe").locator("#tp-bar [data-palette]")
            assert tools.count() == 4
            tools.first.press("Enter")
            wait_for_js(page, "document.querySelector('#cut-line').getAttribute('aria-pressed') === 'true'", 5000)
            assert page.locator("#cut-grp").is_hidden(), "nothing to say yet: the panel keeps the molecule"
            page.click("#draw-reactivity")
            wait_for_js(page, "document.querySelector('#cut-line').getAttribute('aria-pressed') === 'false'")
            page.click("#draw-structure")
            assert page.locator("#cut-grp").is_hidden()
            if width == 820:
                rotate_with_focus(page, tabs)
            assert not [e for e in run.errs if e[0] == "pageerror"]
            print("OK", width)
        finally:
            run.close()


with sync_playwright() as browser:
    check(browser, 1440, 900)
    check(browser, 820, 1180)
