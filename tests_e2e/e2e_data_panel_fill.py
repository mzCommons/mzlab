"""Automatic Data plots fill tall windows and keep manual heights."""
# covers: mzlab/web/tabs.js
from playwright.sync_api import sync_playwright
from lib import Run, frames, free_port, mz, ready, wait_for_js


def check(browser, sample, count):
    run = Run(port=free_port(), wd="/tmp/wd_data_fill")
    try:
        page = run.page(browser, viewport={"width": 1440, "height": 1250})
        page.set_input_files("#pick", [mz(sample)])
        frames(page, 4)
        page.click("text=Load data")
        ready(page)
        wait_for_js(page, f"stackOrder().length === {count}")
        # an active integration tool keeps room under the chart on purpose (app-pbar.css): measured without it
        page.evaluate("stackOrder().forEach(p => { if (p._mode) p._mode('zoom'); })")
        sizes = "stackOrder().map(p => p.h)"
        for height in (1250, 560, 720, 1060, 1250):
            page.set_viewport_size({"width": 1440, "height": height})
            frames(page, 12)
            page.evaluate("Promise.all(document.getAnimations().filter(a => a.transitionProperty === 'top').map(a => a.finished))")
            heights = page.evaluate(sizes)
            assert min(heights) >= 190 and max(heights) - min(heights) <= 1, heights
            bottom, overflow = page.evaluate("""() => {
                const last = stackOrder().at(-1).el.getBoundingClientRect();
                return [innerHeight-last.bottom, document.documentElement.scrollHeight-innerHeight];
            }""")
            if min(heights) == 190 and bottom < 0:
                assert overflow >= -bottom - 1
            else:
                assert 15 <= bottom <= 25 and overflow <= 1, (sample, height, bottom, overflow)
            frames(page, 5)
            assert page.evaluate(sizes) == heights
        page.evaluate("stackOrder()[0].el.style.height = '280px'")
        frames(page, 10)
        manual = page.evaluate(sizes)
        assert manual[0] == 280
        page.set_viewport_size({"width": 1440, "height": 1320})
        frames(page, 10)
        assert page.evaluate(sizes) == manual
        print("OK", count, flush=True)
    finally:
        run.close()


with sync_playwright() as pw:
    for sample, count in (("B_FullMass-t0", 2), ("HR_DDA-Exploris-t30", 3), ("B_MRM-t0", 1)):
        check(pw, sample, count)
