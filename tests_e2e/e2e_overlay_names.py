"""Overlaid spectra keep distinct legend labels, with the full name on focus and hover."""
# covers: mzlab/web/picchi.js
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
from lib import Run, free_port, wait_for_js

DATA = Path(__file__).resolve().parents[1] / "tests/data/groups"
PREFIX = "Demo_" + "CalibrationBatch" * 6
NAMES = [PREFIX + "_run001", PREFIX + "_run002", PREFIX + "_replicate_B_CalibrationBatch_run002", "Short"]
SOURCES = ["Air_t0_r1", "Air_t5_r1", "Air_t10_r1", "Air_t0_r2"]
SPEC = "E.panels.find(p => p.type === 'spec')"

run = Run(port=free_port(), wd="/tmp/wd_overlay_names")
try:
    with sync_playwright() as pw:
        page = run.page(pw, viewport={"width": 1440, "height": 900}, has_touch=True)
        wait_for_js(page, "window.qqReady && window.AVVIO && AVVIO.stato !== 'pending'", 60000)
        page.set_input_files("#pick", [
            {"name": name + ".mzML", "mimeType": "application/octet-stream", "buffer": (DATA / (source + ".mzML")).read_bytes()}
            for name, source in zip(NAMES, SOURCES, strict=True)
        ])
        wait_for_js(page, "E.files.length === 4 && OPENNOW.busy() === 0", 60000)
        page.locator("#flst input.gall:not(:checked)").first.click()
        wait_for_js(page, SPEC + "?.el.querySelector('input[data-o=all]')")
        page.evaluate(SPEC + ".el.querySelector('input[data-o=all]').click()")
        wait_for_js(page, SPEC + "._a?.data?.length === 4")
        labels = page.locator(".pnl.spec .leg2 > span")
        full = page.evaluate(SPEC + "._a.data.map(x => x.f.label)")
        assert sorted(full) == sorted(NAMES)
        for width, height in [(1440, 900), (1180, 820), (820, 1180)]:
            page.set_viewport_size({"width": width, "height": height})
            expect(labels).to_have_count(4)
            shown = labels.all_inner_texts()
            assert len(set(shown)) == 4, shown
            for i, name in enumerate(full):
                if name == "Short":
                    assert shown[i] == name
                    continue
                assert shown[i].endswith(name[-7:]) and len(shown[i]) <= 25
                expect(labels.nth(i)).to_have_attribute("aria-description", name)
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        long_names = [name for name in full if name != "Short"]
        first = labels.nth(full.index(long_names[0]))
        first.hover()
        tip = page.locator("#qtip")
        expect(tip).to_be_visible()
        expect(tip).to_have_text(long_names[0])
        page.keyboard.press("Escape")
        expect(tip).to_be_hidden()
        page.mouse.move(1, 1)
        second = labels.nth(full.index(long_names[1]))
        first.focus()
        page.keyboard.press("Tab")
        expect(second).to_be_focused()
        expect(tip).to_be_visible()
        expect(tip).to_have_text(long_names[1])
finally:
    run.close()
