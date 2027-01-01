"""Editable sample metadata must reject overflow before changing the underlying file."""
# covers: mzlab/web/samples-panel.js
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import numpy as np
from lib import ROOT, Run, open_first, ready, stage, sync_playwright
from playwright.sync_api import expect

sys.path.insert(0, str(ROOT / "tools"))
from dati_sintetici import full_scan

r = Run(port=10451, wd="/tmp/wd_sample_overflow")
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
        conc = pg.locator(row + "[data-m=conc]")
        error = pg.locator("#cmp-msg.bad")
        conc.fill("5")
        pg.keyboard.press("Tab")
        expect(conc).to_have_value("5")

        def reject(field, text, key, previous):
            field.fill(text)
            pg.keyboard.press(key)
            expect(field).to_have_value(previous)
            expect(error).to_have_text(pg.evaluate("I18N.t('meta.err.num')"))
            assert pg.evaluate("[E.files[0].time, E.files[0].conc]") == [60, 5]

        reject(conc, "9" * 500, "Tab", "5")
        for key in ("Enter", "Tab"):
            reject(time, "9" * 500, key, "60")
        pg.select_option("#cmp-tu", "h")
        for key in ("Enter", "Tab"):
            # A finite number of hours can still overflow when stored in minutes.
            reject(time, "1" + "0" * 308, key, "1")

        time.fill("2")
        pg.keyboard.press("Enter")
        expect(time).to_have_value("2")
        assert pg.evaluate("E.files[0].time") == 120
        conc.fill("")
        pg.keyboard.press("Tab")
        expect(conc).to_have_value("")
        assert pg.evaluate("E.files[0].conc") is None
        role.select_option("dark")
        time.fill("-1")
        pg.keyboard.press("Enter")
        expect(time).to_have_value("-1")
        assert pg.evaluate("E.files[0].time") == -60
finally:
    r.close()
