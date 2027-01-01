"""The Data history and zoom buttons explain why they are disabled.
Hover first so the tooltip cache also has to follow keyboard edits.
"""
# covers: mzlab/web/tooltip.js, mzlab/web/history.js, mzlab/web/azioni-barra.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright
from lib import Run, frames, free_port, ready
from synth import write_full


def check(page):
    undo = page.locator("#np-undo")
    redo = page.locator("#np-redo")
    fit = page.locator('#pbar [data-a="fit"]')
    tip = page.locator("#qtip")

    def reason(button, text):
        expect(button).to_be_disabled()
        button.hover(force=True)
        expect(tip).to_be_visible()
        expect(tip).to_have_text(text)
        expect(button).to_have_attribute("aria-description", text)
        page.mouse.move(1, 1)
        expect(tip).to_be_hidden()

    def available(button, key):
        expect(button).to_be_enabled()
        text = page.evaluate("key => I18N.t(key)", key)
        assert button.evaluate("b => b.dataset.tip || b.title") == text
        assert button.get_attribute("aria-description") in (None, text)

    group = page.locator("#g-tools")
    page.locator("#np-closeall").press("Shift+Tab")
    expect(group).to_be_focused()
    expect(tip).to_be_visible()
    expect(tip).to_have_text("Nothing to undo · Nothing to redo · Reset zoom: The chart is not zoomed")
    expect(group).to_have_accessible_name(tip.inner_text())
    page.keyboard.press("Escape")
    expect(tip).to_be_hidden()
    expect(group).to_be_focused()
    page.keyboard.press("Tab")
    expect(page.locator("#np-closeall")).to_be_focused()
    reason(undo, "Nothing to undo")
    reason(redo, "Nothing to redo")
    reason(fit, "The chart is not zoomed")
    page.evaluate("E.panels.find(p => p.type === 'chrom').cv.focus()")
    page.keyboard.press("+")
    expect(group).to_have_accessible_name("Nothing to redo")
    available(undo, "history.btn.undo")
    available(fit, "panel.fit.title")
    undo.press("Enter")
    expect(redo).to_be_focused()
    available(redo, "history.btn.redo")
    reason(undo, "Nothing to undo")
    reason(fit, "The chart is not zoomed")
    redo.press("Enter")
    expect(undo).to_be_focused()
    available(fit, "panel.fit.title")
    reason(redo, "Nothing to redo")


with TemporaryDirectory() as folder, sync_playwright() as browser:
    sample = Path(folder) / "synthetic.mzML"
    write_full(sample, 0)
    run = Run(port=free_port(), wd=str(Path(folder) / "profile"))
    try:
        page = run.page(browser, viewport={"width": 1440, "height": 900})
        page.set_input_files("#pick", sample)
        frames(page, 4)
        page.click("text=Load data")
        ready(page)
        check(page)
        print("OK disabled reasons and shortcut hints")
    finally:
        run.close()
