"""Error reports and transient confirmations share the bottom edge without covering each other."""
# covers: mzlab/web/errori.js
from lib import Run, frames, free_port, sync_playwright


def separated(page):
    frames(page, 4)
    rects = page.evaluate("""() => ['#errbox', '.toast-msg.show'].map(s => {
        const {left, top, right, bottom} = document.querySelector(s).getBoundingClientRect();
        return [left, top, right, bottom];
    })""")
    width, height = page.viewport_size["width"], page.viewport_size["height"]
    for left, top, right, bottom in rects:
        assert 0 <= left < right <= width and 0 <= top < bottom <= height, (width, height, rects)
    a, b = rects
    assert a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1], (width, height, rects)


run = Run(port=free_port(), wd="/tmp/wd_notice_overlap")
try:
    with sync_playwright() as pw:
        page = run.page(pw, touch=True, viewport={"width": 1280, "height": 800})
        page.wait_for_function("window.ERRORI && typeof sampleFileWarning === 'function' && typeof toast === 'function'")
        page.evaluate("sampleFileWarning('load.unit.none', ['std_10nM.mzML'])")
        page.locator(".toast-msg .x").wait_for()
        bottom = "getComputedStyle(document.querySelector('#toast-container')).bottom"
        original = page.evaluate(bottom)
        page.evaluate("ERRORI.segnala(new Error('Synthetic warning overlap'))")
        for width, height in [(1280, 800), (820, 1180), (1180, 820), (640, 360), (390, 844)]:
            page.set_viewport_size({"width": width, "height": height})
            separated(page)
        page.locator(".toast-msg .x").tap()
        page.locator(".toast-msg").wait_for(state="detached")
        assert page.is_visible("#errbox")
        page.set_viewport_size({"width": 820, "height": 1180})
        page.evaluate("toast('Copied')")
        separated(page)
        page.set_viewport_size({"width": 640, "height": 360})
        separated(page)
        page.locator("#errbox .errx").tap()
        assert not page.is_visible("#errbox")
        assert page.evaluate(bottom) == original
        print("OK: confirmations and warning controls remain clear of the error panel")
finally:
    run.close()
