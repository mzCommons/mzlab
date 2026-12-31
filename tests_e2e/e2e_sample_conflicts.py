"""The loading table marks the files of an experiment that cannot be compared, in the cell the finding is about: a file on another m/z range, a concentration of another kind. A second table or an edit asks again."""
# covers: mzlab/web/samples-conflicts.js, mzlab/web/shell.js
import re
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright

from lib import Run, axe_path, free_port, show_table, stage, wait_for_js
from synth import write_full

NAMES = ["Exp_t000min", "Exp_t010min", "Exp_t020min"]
# a mark: the row, its cell, its words
MARKS = """() => [...document.querySelectorAll("#flist .samp-conflict")].map(x => [x.closest("tr").querySelector(".ldname").title, ["[data-exp]", "[data-k=conc]", ".ldname"].find(k => x.closest("td").querySelector(k)), x.getAttribute("aria-label")])"""


def main():
    with TemporaryDirectory() as tmp:
        paths = [Path(tmp, f"{n}.mzML") for n in NAMES]
        for i, path in enumerate(paths):
            write_full(path, 10 * i, seed=i)
        r = Run(free_port(), str(Path(tmp, "wd")))
        with sync_playwright() as p:
            pg = r.page(p, viewport={"width": 1280, "height": 900})
            pg.goto(f"http://127.0.0.1:{r.port}/")
            stage(pg, [str(path) for path in paths])
            wait_for_js(pg, "() => SAMPLES.files().length === 3 && !RUOLI.busy() && !OPENNOW.busy()")
            show_table(pg)
            wait_for_js(pg, "() => !!window.SAMPCONF")
            assert pg.evaluate(MARKS) == []
            # the header of one file says another range: the mark is beside its scan type, and only there
            pg.evaluate("() => { const f = SAMPLES.files().find(x => x.file === 'Exp_t010min.mzML'); f.mz_min = 900; f.mz_max = 1500; renderFiles(); }")
            mark = pg.locator("#flist .samp-conflict")
            expect(mark).to_have_count(1)
            got = pg.evaluate(MARKS)
            assert got == [["Exp_t010min.mzML", "[data-exp]", "m/z range differs from the other files of this experiment."]], got
            mark.focus()
            expect(mark).to_be_focused()
            # it stays through a repaint, and two answers never leave two marks
            pg.evaluate("() => { renderFiles(); renderFiles(); }")
            expect(mark).to_have_count(1)
            if axe_path():
                pg.add_script_tag(path=axe_path())
                bad = pg.evaluate("axe.run('#flist', {runOnly: {type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21aa']}}).then(r => r.violations.filter(v => v.nodes.some(n => /samp-conflict/.test(n.html))).map(v => v.id))")
                assert not bad, bad
            pg.evaluate("() => { const f = SAMPLES.files().find(x => x.file === 'Exp_t010min.mzML'), o = SAMPLES.files()[0]; f.mz_min = o.mz_min; f.mz_max = o.mz_max; renderFiles(); }")
            expect(mark).to_have_count(0)
            # a mass beside two amounts: the mark is in the cell of the concentration
            pg.evaluate("() => samplesEdit(SAMPLES.files().map((f, i) => ({ file: f.file, role: 'std', conc: i + 1, cunit: i ? 'µM' : 'mg/L' })))")
            pg.evaluate("() => { document.activeElement.blur(); document.dispatchEvent(new Event('filelist')); }")
            expect(mark).to_have_count(1)
            got = pg.evaluate(MARKS)
            assert got[0][:2] == ["Exp_t000min.mzML", "[data-k=conc]"] and re.search("unit cannot be compared", got[0][2]), got
            thrown = [e for e in r.errs if e[0] == "pageerror"]
            assert not thrown, thrown
        r.close()
    print("each conflict is marked in its own cell")


if __name__ == "__main__":
    main()
