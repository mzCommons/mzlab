"""Invalid feature lists return focus to the input without overriding later navigation."""
# covers: mzlab/web/tabella.js
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from playwright.sync_api import expect, sync_playwright

from lib import Run, drawer, free_port, ready, stage

sys.path.insert(0, "tools")
import dati_sintetici as ds

with TemporaryDirectory() as tmp, sync_playwright() as pw:
    sample = Path(tmp) / "sample.mzML"
    ds.hr_series(sample, np.random.default_rng(8), [(321.4567, 6., .06, 1e5)])
    run = Run(port=free_port(), wd=str(Path(tmp) / "work"))
    try:
        page = run.page(pw, qaqc=True, viewport={"width": 1280, "height": 800})
        stage(page, [sample])
        page.click("text=Load data")
        ready(page)
        drawer(page, "stat")
        field = page.locator("#feat-list")
        action = page.locator("#feat-go")
        other = page.locator("#np-set")
        field.fill("invalid; 1")
        page.keyboard.press("Tab")
        expect(action).to_be_focused()
        page.keyboard.press("Enter")
        expect(page.locator("#feat-msg")).not_to_be_empty()
        expect(field).to_be_focused()
        expect(field).to_have_value("invalid; 1")
        action.focus()
        action.evaluate("b => {b.click(); document.querySelector('#np-set').focus()}")
        expect(action).to_be_enabled()
        expect(other).to_be_focused()
    finally:
        run.close()
