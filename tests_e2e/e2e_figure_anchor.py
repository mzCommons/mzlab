"""Download menus stay by the chart button for keyboard, pointer and touch input."""
# covers: mzlab/web/pannelli.js, mzlab/web/azioni-barra.js
from pathlib import Path
from tempfile import TemporaryDirectory

from lib import ROOT, Run, frames, free_port, ready, sync_playwright, wait_for_js
from lib_hr import load


def check(page, panel, action):
    trigger = page.locator(f'.pnl.{panel}:visible [data-a="dl"]:visible').first
    menu = page.locator("#ctx")
    keyboard = action in ("Enter", "Space")
    if keyboard:
        trigger.press(action)
    elif action == "tap":
        trigger.tap()
    else:
        trigger.click()
    menu.get_by_role("menuitem", name="Export figure", exact=True).wait_for()
    frames(page, 3)
    button, box = trigger.bounding_box(), menu.bounding_box()
    if keyboard:
        assert menu.evaluate("m => m.contains(document.activeElement)"), "menu did not take focus"
    page.keyboard.press("Escape")
    menu.wait_for(state="hidden")
    if keyboard:
        assert trigger.evaluate("b => document.activeElement === b"), "Escape lost the button"
    gap = max(box["x"] - button["x"] - button["width"], button["x"] - box["x"] - box["width"],
              box["y"] - button["y"] - button["height"], button["y"] - box["y"] - box["height"])
    assert gap <= 18, (page.viewport_size, panel, action, button, box)


def run(pw, touch, sizes):
    with TemporaryDirectory() as tmp:
        r = Run(port=free_port(), wd=str(Path(tmp) / "wd"))
        try:
            page = r.page(pw, touch=touch, viewport=dict(width=sizes[0][0], height=sizes[0][1]))
            load(page, [ROOT / "site/static/esempi/FullScan-0min.mzML"], wait=0, n=1)
            ready(page)
            wait_for_js(page, "E.panels.some(p => p.type === 'chrom' && p._a?.sr?.[0]?.x.length)")
            for width, height in sizes:
                page.set_viewport_size(dict(width=width, height=height))
                frames(page, 5)
                for panel in ("chrom", "spec"):
                    for action in ("Enter", "Space", "tap" if touch else "click"):
                        check(page, panel, action)
                print("OK", width, height, "touch" if touch else "mouse")
        finally:
            r.close()


with sync_playwright() as pw:
    run(pw, False, [(1280, 900), (1440, 900)])
    run(pw, True, [(820, 1180), (1180, 820)])
