"""Switching Data and Drawing keeps the sidebar action in sync with the current view."""
# covers: mzlab/web/barra.js
from lib import ROOT, Run, free_port, frames, sync_playwright, wait_for_js


def check(page):
    button = page.locator("#sb-toggle")
    action = "Hide panels" if button.get_attribute("aria-pressed") == "true" else "Show panels"
    assert button.locator(".tl").text_content() == action, button.aria_snapshot()
    assert page.get_by_role("button", name=action, exact=True).and_(button).count() == 1, button.aria_snapshot()


with sync_playwright() as pw:
    run = Run(port=free_port(), wd="/tmp/wd_sidebar_label")
    try:
        page = run.page(pw, touch=True, viewport={"width": 1440, "height": 900})
        examples = ROOT / "mzlab/web/esempi"
        page.set_input_files("#pick", [str(examples / f"FullScan-{t}min.mzML") for t in (0, 30)])
        wait_for_js(page, "document.querySelectorAll('#flist input[data-k=use]').length === 2")
        button = page.locator("#sb-toggle")
        page.click("#nav [data-v=draw]")
        wait_for_js(page, "window.TPDraw?.ready()", 60000)
        if button.get_attribute("aria-pressed") == "true":
            button.press("Enter")
        check(page)
        page.click("#nav [data-v=data]")
        check(page)
        page.set_viewport_size({"width": 1280, "height": 800})
        frames(page, 8)
        assert page.locator("#dfiles").is_visible()
        assert button.get_attribute("aria-pressed") == "true", button.aria_snapshot()
        check(page)
        button.press("Space")
        check(page)
        page.set_viewport_size({"width": 820, "height": 1180})
        frames(page, 5)
        assert button.locator(".tl").text_content() == "Files (2)"
        page.tap("#nav [data-v=draw]")
        check(page)
        button.tap()
        check(page)
        page.tap("#nav [data-v=data]")
        assert button.locator(".tl").text_content() == "Files (2)"
    finally:
        run.close()
