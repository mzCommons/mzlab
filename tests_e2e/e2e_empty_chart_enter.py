"""Enter on a chromatogram needs a time coordinate to open a spectrum."""
# covers: mzlab/web/eventi.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port, ready, loaded
from misura_lista_molti import small_files


with sync_playwright() as pw, TemporaryDirectory() as tmp:
    run = Run(port=free_port(), wd="/tmp/wd_empty_chart_enter")
    try:
        page = run.page(pw)
        page.set_input_files("#pick", small_files(Path(tmp), 1))
        loaded(page)
        ready(page)
        panels = page.locator("#dpanels canvas")
        chart = page.locator("#dpanels .pnl.chrom canvas")

        def focus_chart():
            # The first draw makes the canvas focusable. Until then Enter can
            # activate the still-focused Add chromatogram button a second time.
            expect(chart).to_have_attribute("tabindex", "0")
            chart.focus()
            expect(chart).to_be_focused()

        # The cursor on a loaded trace still opens another spectrum.
        focus_chart()
        before = panels.count()
        page.keyboard.press("Enter")
        expect(panels).to_have_count(before + 1)
        ready(page)
        page.locator("#flst input[type=checkbox]").first.uncheck()
        expect(panels).to_have_count(0)
        page.locator("#np-chrom").click()
        expect(panels).to_have_count(1)
        focus_chart()
        page.keyboard.press("Enter")
        page.keyboard.press("Enter")
        ready(page)
        expect(panels).to_have_count(1)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
