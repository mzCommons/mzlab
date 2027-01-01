"""A role change and its undo or redo preserve the sample time hidden by Blank."""
# covers: mzlab/web/samples-table.js, mzlab/web/samples.js, mzlab/web/samples-panel.js
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import numpy as np
from lib import ROOT, Run, open_first, ready, stage, sync_playwright
from playwright.sync_api import expect

sys.path.insert(0, str(ROOT / "tools"))
from dati_sintetici import full_scan

r = Run(port=10377, wd="/tmp/wd_sample_undo_time")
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
        mod = "Meta" if pg.evaluate("/Mac/.test(navigator.platform)") else "Control"

        expect(time).to_have_value("60")
        role.select_option("blank")
        role.select_option("dark")
        expect(role).to_have_value("dark")
        pg.evaluate("document.activeElement.blur()")
        pg.keyboard.press(f"{mod}+z")
        expect(role).to_have_value("blank")
        role.select_option("sample")
        expect(time).to_have_value("60")

        pg.evaluate("document.activeElement.blur()")
        pg.keyboard.press(f"{mod}+z")
        expect(role).to_have_value("blank")
        pg.keyboard.press(f"{mod}+Shift+z")
        expect(role).to_have_value("sample")
        expect(time).to_have_value("60")
finally:
    r.close()
