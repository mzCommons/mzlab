"""Selecting a transition in a long MRM picker keeps the keyboard focus visible.
The synthetic channels have distinct IDs and the same short trace."""
# covers: mzlab/web/canali.js
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright
from lib import ROOT, Run, frames, free_port, ready

sys.path.insert(0, str(ROOT / "tools"))
from dati_sintetici import _chrom, _write  # noqa: E402


def check(page, source):
    page.set_input_files("#pick", str(source))
    page.click("text=Load data")
    ready(page)
    trigger = page.locator(".pnl.mrm .canb")
    picker = page.locator(".pnl.mrm .can-pop")
    rows = picker.get_by_role("treeitem")
    trigger.press("ArrowDown")
    expect(rows).to_have_count(120)
    assert picker.evaluate("el => el.scrollHeight > el.clientHeight")
    page.keyboard.press("End")
    expect(rows.last).to_be_focused()
    top = page.evaluate("scrollY")

    def visible(row):
        frames(page, 3)
        expect(row).to_be_focused()
        expect(row).to_have_attribute("aria-selected", "true")
        expect(row).to_be_in_viewport(ratio=0.99)
        assert page.evaluate("scrollY") == top

    page.keyboard.press("Enter")
    visible(rows.last)
    page.keyboard.press("Escape")
    expect(trigger).to_be_focused()
    trigger.press("ArrowDown")
    visible(rows.last)
    page.keyboard.press("ArrowUp")
    page.keyboard.press("Space")
    visible(rows.nth(118))
    expect(rows.last).to_have_attribute("aria-selected", "true")


with TemporaryDirectory() as tmp, sync_playwright() as pw:
    path = Path(tmp) / "channels.mzML"
    channels = range(1, 121)
    _write(path, [], [_chrom(i, f"SRM SIC Q1={len(channels) + 1} Q3={n} sample=1 transition={n}",
                             [0, 1, 2], [1, 3, 1]) for i, n in enumerate(channels)])
    run = Run(port=free_port(), wd=str(Path(tmp) / "profile"))
    try:
        check(run.page(pw, viewport={"width": 820, "height": 1180}), path)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
print("OK MRM channel focus stays visible")
