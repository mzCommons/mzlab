"""`set_viewport_size` for the browser tests: it returns when the page has laid itself out at the new size.
`innerWidth` is new before the media queries and the `resize` handlers fold the header and the bars: a test that measured at once found a button outside the page."""
from playwright.sync_api import Page

_real, _pause = Page.set_viewport_size, Page.wait_for_timeout


def resize(self, viewport_size):
    """Two drawn frames after the change, at most 1 s (a test may stop the clock of the page)."""
    _real(self, viewport_size)
    try:
        self.evaluate("() => { window.__sized = 0; requestAnimationFrame(() => requestAnimationFrame(() => { window.__sized = 1; })); }")
        for _ in range(50):
            if self.evaluate("window.__sized !== 0"): return
            _pause(self, 20)
    except Exception: pass       # the page is moving to another address


Page.set_viewport_size = resize
