"""A corrected feature CSV can be selected again without changing its path."""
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
    csv = Path(tmp) / "features.csv"
    run = Run(port=free_port(), wd=str(Path(tmp) / "work"))
    try:
        page = run.page(pw, qaqc=True, viewport={"width": 1280, "height": 800})
        stage(page, [sample])
        page.click("text=Load data")
        ready(page)
        drawer(page, "stat")
        picker = page.locator("#feat-file")
        csv.write_text("bad,field\n1,2\n", encoding="utf-8")
        picker.set_input_files(csv)
        expect(page.locator("#feat-msg")).not_to_be_empty()
        assert not page.evaluate("!!TABELLA.table")
        csv.write_text("mz,rt,sample.mzML\n321.4567,6.0,100\n", encoding="utf-8")
        picker.set_input_files(csv)
        page.wait_for_function("TABELLA.table?.features.length === 1", timeout=10000)
    finally:
        run.close()
