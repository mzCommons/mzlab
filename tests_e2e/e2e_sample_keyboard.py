"""Editing a sample must preserve keyboard navigation when the table repaints."""
# covers: mzlab/web/samples-panel.js
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import numpy as np
from lib import ROOT, Run, open_first, ready, stage, sync_playwright
from playwright.sync_api import expect

sys.path.insert(0, str(ROOT / "tools"))
from dati_sintetici import full_scan

r = Run(port=10425, wd="/tmp/wd_sample_keyboard")
try:
    with TemporaryDirectory() as folder, sync_playwright() as p:
        pg = r.page(p, qaqc=True)
        sample = Path(folder) / "S_t60.mzML"
        full_scan(sample, 60, np.random.default_rng(4))
        stage(pg, [sample])
        open_first(pg)
        ready(pg)
        pg.evaluate("BARRA.show('stat')")
        row = "#cmp-tab [data-f='S_t60.mzML']"
        role = pg.locator(row + "[data-m=type]")
        time = pg.locator(row + "[data-m=time]")
        concentration = pg.locator(row + "[data-m=conc]")
        time.fill("45")
        pg.keyboard.press("Tab")
        expect(concentration).to_be_focused()
        expect(time).to_have_value("45")

        time.fill("50")
        pg.keyboard.press("Shift+Tab")
        expect(role).to_be_focused()
        expect(time).to_have_value("50")

        time.fill("31")
        pg.keyboard.press("Enter")
        expect(time).to_be_focused()
        expect(time).to_have_value("31")
        pg.keyboard.press("Tab")
        expect(concentration).to_be_focused()

        concentration.fill("2")
        pg.keyboard.press("Tab")
        expect(pg.locator(row + "[data-m=cunit]")).to_be_focused()
        pg.keyboard.press("Tab")
        replicate = pg.locator(row + "[data-m=rep]")
        expect(replicate).to_be_focused()
        replicate.fill("R1")
        pg.keyboard.press("Tab")
        expect(pg.locator("#cmp-exp")).to_be_focused()
finally:
    r.close()
