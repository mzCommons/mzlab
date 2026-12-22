"""The way to the canvas of Flow for the tests of the canvas: the tab opens the page of Flow, Advanced the canvas over it (docs/agenti/flow-button.md).
A test of the page itself clicks #flow-start."""


def click(real, page, selector, *a, **k):
    """The click of a test on a tab of the menu, one step longer where the canvas is involved. `real` is Playwright's own click."""
    if not (isinstance(selector, str) and selector.startswith("#nav ") and "data-v" in selector):
        return real(page, selector, *a, **k)
    def canvas():
        return page.evaluate("document.documentElement.classList.contains('flow-canvas')")
    if "flow" in selector:
        if canvas():
            return None
        real(page, selector, *a, **k)
        return None if canvas() else real(page, "#flow-advanced")          # a canvas left open comes back with the tab
    if canvas():
        real(page, "#flow-back")          # the open canvas covers the menu
    return real(page, selector, *a, **k)
