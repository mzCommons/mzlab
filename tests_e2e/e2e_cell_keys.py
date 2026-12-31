"""Typing down a list: in the sample table and in the Files step of Flow, Enter and ↓ go to the field below, Shift+Enter and ↑ to the one above,
with its text selected, also when the edit draws the table again. The rows of the table do not move while the focus is in them. Synthetic files."""
# covers: mzlab/web/campi.js, flow/lazy/flow-button-roles.js, mzlab/web/shell.js, mzlab/web/columns-samples.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

import lib
from lib import ROOT, Run, build_feat, free_port, loaded, show_table, wait_for_js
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
        samples = [Path(folder) / f"Trial-{c}-{n}min.mzML" for n, c in enumerate("abcdef", 1)]      # the names give the times 1 to 6
        for i, path in enumerate(samples):
            write_full(path, 5 * i, seed=i)
        pg = r.page(p, viewport={"width": 1280, "height": 900})
        pg.set_input_files("#pick", samples)
        pg.wait_for_function("ST.files.length === 6")
        pg.wait_for_function("typeof E !== 'undefined' && E.files.filter(f => !f.gone).length === 6 && RUOLI.busy() === 0")
        loaded(pg)
        show_table(pg)
        cells = pg.locator("#flist input[data-k=time]")
        expect(cells).to_have_count(6)

        def at():
            label, value, whole = pg.evaluate(AT)
            return next(c for c in "abcdef" if f"Trial-{c}" in label), value, whole

        def reach(key, name, value):
            pg.keyboard.press(key)
            pg.evaluate(SETTLED)      # the table draws itself again after a committed edit
            assert at() == (name, value, True), (key, at())

        rows = "[...document.querySelectorAll('#flist tbody .ldname')].map(e => e.title.split('-')[1]).join('')"
        stored = "Object.fromEntries(ST.files.map(f => [f.name.split('-')[1], f.time]))"

        # six times typed out of order: each stays in its sample and the rows do not move
        cells.first.click()
        pg.keyboard.press("ControlOrMeta+a")
        for name, value, below in zip("abcdef", ["30", "5", "60", "1", "45", "10"], ["b", "c", "d", "e", "f", None]):
            pg.keyboard.type(value)
            if below:
                reach("Enter", below, str("abcdef".index(below) + 1))
            assert pg.evaluate(rows) == "abcdef", pg.evaluate(rows)
        pg.keyboard.press("Enter")      # the last row keeps the focus
        pg.evaluate(SETTLED)
        assert at()[:2] == ("f", "10"), at()
        reach("ArrowUp", "e", "45")
        reach("Shift+Enter", "d", "1")
        assert pg.evaluate(rows) == "abcdef", pg.evaluate(rows)
        assert pg.evaluate(stored) == {"a": 30, "b": 5, "c": 60, "d": 1, "e": 45, "f": 10}, pg.evaluate(stored)
        pg.locator("#wtable .samphead b").click()      # the focus leaves the table: now the rows are sorted
        wait_for_js(pg, rows + " === 'dbfaec'")
        print("sample table passed")

        pg.locator("#flow-start").click()
        files = pg.locator(".flow-files")
        times = files.get_by_label("in minutes").and_(files.locator("input[data-col=flow-time]"))
        expect(files.locator(".flow-file input[type=checkbox]")).to_have_count(6)
        expect(times).to_have_count(6)
        listed = "[...document.querySelectorAll('input[data-col=flow-time]')].map(i => [i.getAttribute('aria-label').match(/Trial-(.)/)[1], i.value])"
        wait_for_js(pg, listed + ".every(([, value]) => value !== '')")      # the fields are empty until the first plan says the times
        order = pg.evaluate(listed)
        names = [n for n, _ in order]
        typed = ["31", "6", "61", "2", "46", "11"]
        times.first.click()
        pg.keyboard.press("ControlOrMeta+a")
        for k, value in enumerate(typed):
            pg.keyboard.type(value)
            if k < 5:
                reach("Enter", names[k + 1], order[k + 1][1])
        pg.keyboard.press("Tab")
        wait_for_js(pg, "ST.files.map(f => f.time).sort((a, b) => a - b).join() === '2,6,11,31,46,61'")
        assert pg.evaluate(stored) == {n: int(v) for n, v in zip(names, typed)}, pg.evaluate(stored)
        assert pg.evaluate(listed) == [[n, v] for n, v in zip(names, typed)], pg.evaluate(listed)
        assert not [e for e in r.errs if e[0] != "console.warning"], r.errs
        print("Flow Files passed")
finally:
    r.close()
