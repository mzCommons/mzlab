"""Keyboard and tablet navigation in the Libraries dialog on the built site."""
# covers: mzlab/web/libreria-corpo.js, mzlab/web/libreria-tip.js
from lib import Run, free_port, sync_playwright

r = Run(port=free_port(), wd="/tmp/wd_library_hub")
try:
    with sync_playwright() as pw:
        pg = r.page(pw, has_touch=True, viewport={"width": 820, "height": 1180})
        pg.wait_for_function("!!window.LIB?.open")
        pg.evaluate("LIB.open()")
        tabs = pg.locator("#libdlg [role=tab]")
        tabs.first.wait_for()
        assert tabs.count() == 3
        tabs.first.focus()
        for key, name in [("ArrowLeft", "reg"), ("Home", "spectra"), ("ArrowRight", "cont"), ("End", "reg")]:
            pg.keyboard.press(key)
            selected = pg.locator("#libdlg [role=tab][aria-selected=true]")
            assert selected.get_attribute("id") == "lib-tab-" + name
            assert selected.evaluate("b => document.activeElement === b && b.tabIndex === 0")
            assert pg.locator("#libdlg [role=tabpanel]:visible").count() == 1
            assert pg.locator("#" + selected.get_attribute("aria-controls")).is_visible()
        tabs.first.tap()
        assert pg.locator("#lib-pick").is_visible()
        assert pg.locator("#libdlg").evaluate("d => d.scrollWidth <= d.clientWidth")
        gnps = pg.locator('#libdlg button[aria-controls="lib-tip-gnps"]')
        mona = pg.locator('#libdlg button[aria-controls="lib-tip-mona"]')
        for width, height in ((820, 1180), (1180, 820)):
            pg.set_viewport_size({"width": width, "height": height})
            gnps.scroll_into_view_if_needed()
            box = gnps.bounding_box()
            assert min(box["width"], box["height"]) >= 44, box
            assert box["y"] + box["height"] <= mona.bounding_box()["y"], box
            # Tap near the shared edge, where the next row used to intercept the touch.
            pg.touchscreen.tap(box["x"] + box["width"] / 2, box["y"] + box["height"] - 4)
            assert gnps.get_attribute("aria-expanded") == "true"
            assert mona.get_attribute("aria-expanded") == "false"
            gnps.tap()
            pg.locator("#lib-tip-gnps").wait_for(state="hidden")
        pg.keyboard.press("Escape")
        pg.locator("#libdlg").wait_for(state="hidden")
        print("  ", ("library tabs support keyboard and touch", "ok"))
finally:
    r.close()
