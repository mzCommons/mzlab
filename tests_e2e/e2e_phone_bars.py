# Landscape phone bars leave room for the chart and drawing canvas.
# covers: mzlab/web/app-phone.css
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *


def check_header(pg):
    frames(pg, 10)
    height = pg.locator("header").bounding_box()["height"]
    assert height < 80, height
    assert pg.locator("#stbar").evaluate("e => e.scrollWidth <= e.clientWidth + 1")
    for button in pg.locator("header :is(#nav button, #sb-toggle, #stbar .tb):visible").all():
        rect = button.bounding_box()
        assert min(rect["width"], rect["height"]) >= 44, rect


r = Run(port=free_port(), wd="/tmp/wd_phone_bars")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 750, "height": 342}, has_touch=True,
                    is_mobile=True, user_agent=p.devices["iPhone 13"]["user_agent"])
        stage(pg, [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data")
        ready(pg)
        if pg.locator("#tour-inv-no").is_visible():
            pg.locator("#tour-inv-no").click()
        check_header(pg)
        strip = pg.locator("#pbar .pbrow")
        assert strip.evaluate("""row => {
            const edge = row.getBoundingClientRect().right;
            const action = row.querySelector('[data-a="iauto"]').getBoundingClientRect();
            return action.width >= 44 && action.right <= edge + 1;
        }""")
        pg.locator("#pbar .pbtools [data-a=log]").focus()
        pg.keyboard.press("ArrowRight")
        frames(pg, 5)
        assert pg.locator("#pbar [data-a=iauto]:focus").count()
        pg.locator("#pbar .pbmenu").tap()
        pg.keyboard.press("Escape")
        pg.locator("#nav [data-v=draw]").tap()
        pg.wait_for_selector("html.in-draw")
        check_header(pg)
finally:
    r.close()
    r.report()
