"""Two time courses dropped together stay two experiments: the series read from the names reaches the sample document, and the student can write another one in the table."""
# covers: mzlab/web/ruoli-carica.js, mzlab/web/ruoli-celle.js, mzlab/web/shell.js, mzlab/web/open-now.js, mzlab/web/samples.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright

from lib import Run, free_port, show_table, stage, wait_for_js
from synth import write_full

NAMES = ["ExpA_t000min", "ExpA_t010min", "ExpB_t000min", "ExpB_t010min"]
WANT = {f"{n}.mzML": [n[:4], 1] for n in NAMES}
GOT = "() => Object.fromEntries(SAMPLES_DOC.session(SAMPLES.files()).map(e => [e.file, [e.series, e.replicate]]))"


def main():
    with TemporaryDirectory() as tmp:
        paths = [Path(tmp, f"{n}.mzML") for n in NAMES]
        for i, path in enumerate(paths):
            write_full(path, 10 * (i % 2), seed=i)
        r = Run(free_port(), str(Path(tmp, "wd")))
        with sync_playwright() as p:
            pg = r.page(p, viewport={"width": 1280, "height": 900})
            pg.goto(f"http://127.0.0.1:{r.port}/")
            stage(pg, [str(path) for path in paths])
            wait_for_js(pg, "() => SAMPLES.files().length === 4 && !RUOLI.busy() && !OPENNOW.busy()")
            wait_for_js(pg, "() => SAMPLES.files().every(f => f.cx && f.cx.series)")
            got = pg.evaluate(GOT)
            assert got == WANT, got
            # the table shows the proposed series; writing another one moves the file to a series of its own, and it stays after a repaint
            show_table(pg)
            cell = pg.locator('#flist input[data-k="ser"]')
            assert cell.count() == 4, cell.count()
            row = pg.locator('#flist input[aria-label*="ExpB_t010min"][data-k="ser"]')
            assert row.input_value() == "ExpB" and row.get_attribute("class") == "guess"
            row.fill("ExpC")
            row.press("Enter")
            wait_for_js(pg, "() => SAMPLES.files().find(f => f.file === 'ExpB_t010min.mzML').cx.series === 'ExpC'")
            pg.evaluate("() => renderFiles()")
            assert row.input_value() == "ExpC" and row.get_attribute("class") != "guess"
            got = pg.evaluate(GOT)
            assert got["ExpB_t010min.mzML"] == ["ExpC", 1] and got["ExpB_t000min.mzML"] == ["ExpB", 1], got
            pg.evaluate("() => document.activeElement.blur()")
            pg.keyboard.press("Control+z")
            wait_for_js(pg, "() => SAMPLES.files().find(f => f.file === 'ExpB_t010min.mzML').cx.series === 'ExpB'")
            wait_for_js(pg, "() => [...document.querySelectorAll('#flist input[data-k=\\\"ser\\\"]')].map(x => x.value).join() === 'ExpA,ExpA,ExpB,ExpB'")
            # console warnings of the page (the 3D viewer iframe) are not failures; a script that threw is
            thrown = [e for e in r.errs if e[0] == "pageerror"]
            assert not thrown, thrown
        r.close()
    print("each name group is a series with its own replicate count")


if __name__ == "__main__":
    main()
