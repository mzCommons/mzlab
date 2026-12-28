"""Time sorts the sample view only. Original indices, groups and acquisition order survive."""
# covers: mzlab/web/columns-samples.js, mzlab/web/shell.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

from lib import Run, free_port, show_table, stage
from synth import write_full


def order(page):
    return page.locator("#flist tr[data-nm]").evaluate_all("rows => rows.map(r => r.dataset.nm[0])")


def snapshot(page):
    return page.evaluate("""() => [ST.files.map(f => [f.name, f.time, f.ugrp]), ST.order,
        E.files.map(f => f.file), E.ugOrder]""")


r = Run(port=free_port(), wd="/tmp/wd_sample_sort_time")
try:
    with TemporaryDirectory() as folder, sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1280, "height": 900})
        paths = [Path(folder) / f"{name}.mzML" for name in "ABCDEFG"]
        for i, path in enumerate(paths):
            write_full(path, i, seed=i)
        stage(pg, paths)
        pg.wait_for_function("RUOLI.busy() === 0 && ST.files.every(f => f.prop) && window.GROUPSTAB && window.COLS")
        show_table(pg)
        pg.evaluate("""() => {
          E.ugOrder = ['First', 'Second'];
          for (const f of ST.files) {
            const k = f.name.charCodeAt(0) - 65;
            f.ugrp = k < 5 ? 'First' : 'Second';
            f.tc = 1; f.gT = false; f.ed = 1;
            f.role = k === 4 ? 'dark' : 'sample';
            f.time = [10, 2, null, 2, -3, 10, 2][k];
            const g = E.files.find(x => x.file === f.name);
            Object.assign(g, { time: f.time, role: f.role, ugrp: f.ugrp });
          }
          renderFiles();
        }""")
        before, original = snapshot(pg), order(pg)
        assert original == list("ABCDEFG"), original
        button = pg.locator('#flist [data-colsort="time"]')
        header = pg.locator("#flist th:has(#tunit)")
        for key, direction, expected in (("Enter", "ascending", "EBDACGF"), ("Space", "descending", "EABDCFG")):
            button.press(key)
            expect(header).to_have_attribute("aria-sort", direction)
            expect(button).to_be_focused()
            assert order(pg) == list(expected), order(pg)
            assert snapshot(pg) == before
        pg.select_option("#tunit", "h")
        assert order(pg) == list("EABDCFG"), (order(pg), snapshot(pg), before)
        assert snapshot(pg) == before
        button.press("Enter")
        expect(pg.locator("#flist th[aria-sort]")).to_have_count(0)
        assert order(pg) == original
        assert snapshot(pg) == before
        print("Time sorting preserves groups, ties, missing values, units and underlying order.")
finally:
    r.close()
