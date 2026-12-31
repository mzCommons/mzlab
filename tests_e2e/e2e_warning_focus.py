"""Closing a sample warning restores focus only when focus is still in the warning."""
# covers: mzlab/web/explore.js, mzlab/web/samples.js
from lib import Run, free_port, sync_playwright
from playwright.sync_api import expect


def check(page):
    link = page.locator("#linkpick")
    folder = page.locator("#cartpick")
    warning = page.locator("#toast-container").get_by_role("alert")
    close = warning.get_by_role("button")
    show = "sampleFileWarning('load.unit.none', ['std_10nM.mzML'])"
    page.wait_for_function("typeof sampleFileWarning === 'function' && !!document.querySelector('#linkpick').onclick")
    link.focus()
    page.evaluate(show)
    close.press("Enter")
    expect(warning).to_have_count(0)
    expect(link).to_be_focused()

    page.evaluate(show)
    close.focus()
    folder.focus()
    # Some browsers leave focus outside the button on a pointer click.
    close.dispatch_event("click", {"detail": 1})
    expect(warning).to_have_count(0)
    expect(folder).to_be_focused()

    page.evaluate(show)
    link.focus()
    close.click()
    expect(warning).to_have_count(0)
    expect(link).to_be_focused()


with sync_playwright() as pw:
    for theme in ("light", "dark"):
        run = Run(port=free_port(), wd="/tmp/wd_warning_focus")
        try:
            page = run.page(pw, touch=True, color_scheme=theme, viewport={"width": 820, "height": 1180})
            for width, height in ((820, 1180), (1180, 820), (1280, 800), (1440, 900)):
                page.set_viewport_size({"width": width, "height": height})
                check(page)
                print("  ", (f"warning focus {theme} {width}", "ok"))
        finally:
            run.close()
