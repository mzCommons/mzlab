"""Reopening a scrolled file menu shows the file name above the focused command."""
# covers: mzlab/web/lista-file-menu.js
from playwright.sync_api import expect, sync_playwright

from lib import ROOT, Run, drawer, free_port, loaded, ready

demo = ROOT / "mzlab" / "web" / "esempi"
run = Run(port=free_port(), wd="/tmp/wd_file_menu_reopen")
try:
    with sync_playwright() as p:
        pg = run.page(p, viewport={"width": 1280, "height": 800})
        pg.set_input_files("#pick", [demo / f"FullScan-{t}min.mzML" for t in (0, 5, 30)])
        pg.wait_for_function("ST.files.length === 3")
        loaded(pg)
        pg.click("text=Load data")
        ready(pg)
        pg.set_viewport_size({"width": 640, "height": 250})
        drawer(pg)
        origin = pg.locator("#flst .fl:not(.pr) > input[data-k]").last
        menu = pg.locator("#ctx")
        actions = menu.locator(":scope > [role=menuitem]")
        origin.press("Shift+F10")
        expect(actions.first).to_be_focused()
        pg.keyboard.press("End")
        expect(actions.last).to_be_focused()
        expect(actions.last).to_be_in_viewport(ratio=1)
        assert menu.evaluate("m => m.scrollTop > 0")
        pg.keyboard.press("Escape")
        expect(origin).to_be_focused()
        pg.keyboard.press("Shift+F10")
        expect(actions.first).to_be_focused()
        expect(menu.locator(".menu-title")).to_be_in_viewport(ratio=1)
        expect(actions.first).to_be_in_viewport(ratio=1)
        pg.keyboard.press("Escape")
        expect(origin).to_be_focused()
        print("File menu reopen passed")
finally:
    run.close()
