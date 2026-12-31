"""Two time courses dropped together stay two experiments: the series read from the names reaches the sample document."""
# covers: mzlab/web/ruoli-carica.js, mzlab/web/open-now.js, mzlab/web/samples.js
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright

from lib import Run, free_port, stage, wait_for_js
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
            # console warnings of the page (the 3D viewer iframe) are not failures; a script that threw is
            thrown = [e for e in r.errs if e[0] == "pageerror"]
            assert not thrown, thrown
        r.close()
    print("each name group is a series with its own replicate count")


if __name__ == "__main__":
    main()
