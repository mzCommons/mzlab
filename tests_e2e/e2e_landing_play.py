"""Rotating parts can extend beyond the artwork without widening the file list."""
# covers: mzlab/web/app-files-panel.css
from lib import Run, frames, sync_playwright, wait_for_js

r = Run(port=8983, wd="/tmp/wd_landing_play")
try:
    with sync_playwright() as p:
        pg = r.page(p, touch=True, viewport={"width": 1280, "height": 900})
        wait_for_js(pg, "window.LEAFWIND && document.querySelector('#fl-hint svg.leaf')")
        for width, height in [(1280, 900), (1440, 900), (1024, 768), (768, 1024)]:
            pg.set_viewport_size({"width": width, "height": height})
            frames(pg, 10)   # the side panel folds or opens by itself after a resize: read it once it has settled
            if not pg.locator("#fl-hint").is_visible():
                pg.locator("#sb-toggle").click()
            pg.locator("#fl-hint").wait_for(state="visible")
            result = pg.evaluate("""() => {
                const pane = document.querySelector('#sb-pane');
                const svg = pane.querySelector('#fl-hint svg.leaf');
                const focus = document.activeElement;
                const before = pane.scrollWidth;
                for (const kind of [...LEAFWIND.species, ...LEAFWIND.guests]) {
                    LEAFWIND.replay(kind);
                    if (LEAFWIND.state().active || getComputedStyle(svg).overflow !== 'visible')
                        return kind;
                }
                LEAFWIND.replay('seed-13');
                const blade = svg.querySelector('path');
                blade.style.transformOrigin = '36px 24px';
                blade.style.transform = 'rotate(90deg)';
                return pane.scrollWidth === before && document.activeElement === focus;
            }""")
            assert result is True, (width, result)
            print("OK rotating artwork", width)
finally:
    r.close()
    r.report()
