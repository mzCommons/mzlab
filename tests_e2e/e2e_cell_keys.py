"""Typing down a list: in the sample table and in the Files step of Flow, Enter and ↓ go to the field below, Shift+Enter and ↑ to the one above,
with its text selected, also when the edit draws the table again. Synthetic files."""
# covers: mzlab/web/campi.js, flow/lazy/flow-button-roles.js, mzlab/web/shell.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

import lib
from lib import ROOT, Run, build_feat, free_port, loaded, show_table
from synth import write_full


static = ROOT / "site" / "static"
manifest = static / "wasm-feat" / "manifest.json"
if not (manifest.is_file() and '"feat"' in manifest.read_text(encoding="utf-8")):
    build_feat(static)

# the file of the field with the focus, its value, whether the whole value is selected
AT = """(() => { const a = document.activeElement; return [a.getAttribute('aria-label'), a.value, a.selectionStart === 0 && a.selectionEnd === a.value.length]; })()"""
# after the timer that draws the table again (queued at the change) and a frame
SETTLED = "new Promise(done => setTimeout(() => requestAnimationFrame(done), 0))"

r = Run(port=free_port(), wd="/tmp/wd_cell_keys")
try:
    with TemporaryDirectory() as folder, sync_playwright() as p:
        samples = [Path(folder) / f"Trial-{c}-{n}min.mzML" for n, c in enumerate("abc", 1)]      # the names give the times 1, 2 and 3
        for i, path in enumerate(samples):
            write_full(path, 10 * i, seed=i)
        pg = r.page(p, viewport={"width": 1280, "height": 900})
        pg.set_input_files("#pick", samples)
        pg.wait_for_function("ST.files.length === 3")
        pg.wait_for_function("typeof E !== 'undefined' && E.files.filter(f => !f.gone).length === 3 && RUOLI.busy() === 0")
        loaded(pg)
        show_table(pg)
        cells = pg.locator("#flist input[data-k=time]")
        expect(cells).to_have_count(3)

        def at():
            label, value, whole = pg.evaluate(AT)
            return next(c for c in "abc" if f"Trial-{c}" in label), value, whole

        def reach(key, name, value):
            pg.keyboard.press(key)
            pg.evaluate(SETTLED)      # the table draws itself again after a committed edit
            assert at() == (name, value, True), (key, at())

        # the rows are sorted by time, so the typed times keep their order
        cells.first.click()
        pg.keyboard.press("ControlOrMeta+a")
        pg.keyboard.type("1.2")
        reach("Enter", "b", "2")
        pg.keyboard.type("2.5")      # the selected value is overwritten
        reach("ArrowDown", "c", "3")
        pg.keyboard.type("7")
        reach("ArrowUp", "b", "2.5")
        pg.keyboard.type("2.6")
        reach("Shift+Enter", "a", "1.2")
        reach("Enter", "b", "2.6")
        reach("Enter", "c", "7")
        pg.keyboard.press("Enter")      # the last row keeps the focus
        pg.evaluate(SETTLED)
        assert at()[:2] == ("c", "7"), at()
        pg.wait_for_function("ST.files.map(f => f.time).sort((a, b) => a - b).join() === '1.2,2.6,7'")
        print("sample table passed")

        pg.locator("#flow-start").click()
        files = pg.locator(".flow-files")
        times = files.get_by_label("in minutes").and_(files.locator("input[data-col=flow-time]"))
        expect(files.locator(".flow-file input[type=checkbox]")).to_have_count(3)
        expect(times).to_have_count(3)
        order = pg.evaluate("[...document.querySelectorAll('input[data-col=flow-time]')].map(i => [i.getAttribute('aria-label').match(/Trial-(.)/)[1], i.value])")
        (n1, _), (n2, v2), (n3, v3) = order
        times.first.click()
        pg.keyboard.press("ControlOrMeta+a")
        pg.keyboard.type("1.1")
        reach("Enter", n2, v2)
        pg.keyboard.type("2.7")
        reach("ArrowDown", n3, v3)
        reach("ArrowUp", n2, "2.7")
        reach("Shift+Enter", n1, "1.1")
        pg.wait_for_function("ST.files.map(f => f.time).sort((a, b) => a - b).join() === '1.1,2.7,7'")
        assert not [e for e in r.errs if e[0] != "console.warning"], r.errs
        print("Flow Files passed")
finally:
    r.close()
