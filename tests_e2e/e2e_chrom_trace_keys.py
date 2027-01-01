"""The chromatogram legend toggles the focused trace once and keeps it focused through redraw."""
# covers: mzlab/web/grafici.js, mzlab/web/legende.js
import shutil
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

from lib import Run, frames, free_port, mz, ready, wait_for_js

with TemporaryDirectory() as tmp, sync_playwright() as pw:
    names = [shutil.copy(mz("B_FullMass-t0"), Path(tmp) / f"sample_with_a_long_descriptive_name_t{i}.mzML") for i in range(20)]
    run = Run(port=free_port(), wd=str(Path(tmp) / "work"))
    try:
        page = run.page(pw, viewport={"width": 1180, "height": 820})
        page.set_input_files("#pick", names)
        page.click("text=Load data")
        ready(page)
        page.evaluate("() => { const all = document.querySelector('input.gall'); if (all && !all.checked) all.click(); }")
        wait_for_js(page, "E.files.length === 20 && E.files.every(f => f.vis)")
        panel = page.locator(".pnl.chrom").first
        chip = panel.locator(".lgc")
        chip.press("Enter")
        traces = panel.locator(".tg[data-h]")
        expect(traces).to_have_count(20)
        page.keyboard.press("Tab")
        expect(traces.first).to_be_focused()
        for _ in range(19):
            page.keyboard.press("Tab")
        target = traces.last
        expect(target).to_be_focused()
        expect(target).to_be_in_viewport(ratio=0.9)
        expect(target).to_have_role("button")
        expect(target).to_have_accessible_name(target.inner_text().strip())
        expect(target).to_have_attribute("aria-pressed", "true")
        key = target.get_attribute("data-h")
        for action, visible in (("Enter", False), ("Space", True)):
            page.keyboard.press(action)
            expect(target).to_have_attribute("aria-pressed", str(visible).lower())
            frames(page, 3)
            expect(target).to_be_focused()
            expect(target).to_be_in_viewport(ratio=0.9)
            expect(target).to_have_attribute("data-h", key)
            expect(panel.locator(".tg.off")).to_have_count(0 if visible else 1)
            expect(chip).to_have_attribute("aria-expanded", "true")
        target.click()
        expect(target).to_have_attribute("aria-pressed", "false")
        assert not [e for e in run.errs if e[0] == "pageerror"]
    finally:
        run.close()
