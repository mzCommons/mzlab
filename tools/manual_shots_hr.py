"""Pictures of the high-resolution views of the user documentation (docs/manual/hr/series.md and ms2.md).

Run through tools/manual_shots.py (names: hr-table, hr-blank, hr-pca, hr-kendrick, hr-pfas, ms2-compare). The high-resolution series views need several files
and a feature table, which the example files do not have (HRMS has two files, no table): the series come from tools/dati_sintetici.py and tools/dati_pfas.py,
every number invented. The MS2 comparison uses the MS2 example files of mzlab/web/esempi/.
"""
from __future__ import annotations

import sys
import tempfile
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests_e2e"))
sys.path.insert(0, str(ROOT / "tools"))
from lib import drawer, open_first, ready, stage, wait_for_js  # noqa: E402
import dati_pfas  # noqa: E402
import dati_sintetici as ds  # noqa: E402

OUT = ROOT / "docs" / "manual" / "img"
EX = ROOT / "mzlab" / "web" / "esempi"

# six invented ions, one per behaviour: grows, decays, grows, contaminant (also in the blank), grows, rare
IONS = [(301.1000, 3.0), (352.2000, 4.0), (410.3000, 5.0), (463.1500, 6.0), (518.2500, 7.0), (577.3500, 8.0)]


def _amp(ion: int, t: int, rep: str) -> float:
    k = [1e5 * (1 + t / 15), 6e5 * (1 - t / 120), 2e5 * (1 + t / 30), 8e5, 3e5 * (1 + t / 20), 9e4 if (t == 60 and rep == "a") else 0][ion]
    return k * (1 + 0.04 * (rep == "b") - 0.03 * (rep == "c"))


def series_files(out: Path) -> list[Path]:
    """Eight samples (replicates at 0, 30, 60 min) and one blank; the file names carry the time and the type, as the sample table reads them."""
    files = []
    for t, rep in ((0, "a"), (0, "b"), (0, "c"), (30, "a"), (30, "b"), (60, "a"), (60, "b"), (90, "a")):
        f = out / f"PCA_t{t}_{rep}.mzML"
        ds.hr_series(f, np.random.default_rng(t * 7 + ord(rep)), [(m, rt, 0.06, _amp(i, t, rep)) for i, (m, rt) in enumerate(IONS)])
        files.append(f)
    blank = out / "PCA_Blank_1.mzML"
    ds.hr_series(blank, np.random.default_rng(5), [(IONS[3][0], IONS[3][1], 0.06, 8e5)])
    return files + [blank]


def _load(pg, files) -> None:
    pg.set_viewport_size({"width": 1400, "height": 1200})      # taller than the other pictures: the plot and the table of a view are one below the other
    stage(pg, files)
    open_first(pg)
    pg.wait_for_function(f"typeof E!=='undefined' && E.files.length>={len(files)}", timeout=60000)
    ready(pg)


def _section(pg, name: str) -> None:
    """Open the tool drawer on the statistics tab with only the section `name` open, scrolled to the top of it."""
    drawer(pg, "stat")
    pg.wait_for_selector("#sb-panel-stat details.stat-sec")
    pg.evaluate("n => document.querySelectorAll('#sb-panel-stat details.stat-sec').forEach(d => { d.open = d.dataset.s === n; })", name)
    pg.evaluate("n => document.querySelector(`#sb-panel-stat details.stat-sec[data-s=${n}]`).scrollIntoView({block: 'start'})", name)


def _shot(pg, name: str, whole: bool = False) -> None:
    """The side panel of the statistics views (the charts beside it say nothing about the view and make the file three times heavier), or the whole window."""
    ready(pg)
    pg.mouse.move(2, 2)                                   # no tooltip over the picture
    pg.wait_for_timeout(400)
    if whole:
        pg.screenshot(path=str(OUT / name))
    else:
        pg.locator("#sb-pane").screenshot(path=str(OUT / name))


def _series(pg, tmp: Path) -> None:
    _load(pg, series_files(tmp))
    drawer(pg, "stat")
    pg.wait_for_selector("#feat-list")
    pg.fill("#feat-list", "\n".join(f"{m}; {rt}" for m, rt in IONS))
    pg.click("#feat-go")
    pg.wait_for_function("TABELLA.table && TABELLA.table.features.length === 6", timeout=60000)


def shot_table(pg) -> None:
    with tempfile.TemporaryDirectory() as d:
        _series(pg, Path(d))
        _section(pg, "features")
        _shot(pg, "hr-feature-table.png")


def shot_blank(pg) -> None:
    with tempfile.TemporaryDirectory() as d:
        _series(pg, Path(d))
        _section(pg, "blank")
        pg.fill("#blank-f", "3")
        pg.fill("#blank-n", "1")
        pg.click("#blank-go")
        pg.wait_for_selector("#blank-kept", timeout=30000)
        _shot(pg, "hr-blank.png")


def shot_pca(pg) -> None:
    with tempfile.TemporaryDirectory() as d:
        _series(pg, Path(d))
        _section(pg, "pca")
        pg.fill("#pca-min", "5000")
        pg.fill("#pca-k", "3")
        pg.click("#pca-go")
        pg.wait_for_selector("#pca-scores", timeout=60000)
        _shot(pg, "hr-pca.png")


def _pfas(pg, tmp: Path) -> None:
    dati_pfas.write_set(tmp)
    _load(pg, [tmp / f"{n}.mzML" for n in dati_pfas.NAMES])
    pg.evaluate("t => TABELLA.fromText(t)", dati_pfas.CSV)
    pg.wait_for_function("TABELLA.table && TABELLA.table.features.length === 9", timeout=30000)


def shot_kendrick(pg) -> None:
    with tempfile.TemporaryDirectory() as d:
        _pfas(pg, Path(d))
        _section(pg, "kmd")
        pg.wait_for_selector("#kmd-series tbody tr", timeout=30000)
        _shot(pg, "hr-kendrick.png")


def shot_pfas(pg) -> None:
    with tempfile.TemporaryDirectory() as d:
        _pfas(pg, Path(d))
        _section(pg, "pfas")
        pg.click("#pfas-go")
        pg.wait_for_function("PFAS.result && PFAS.result.rows.length === 9", timeout=120000)
        _shot(pg, "hr-pfas.png")


def shot_compare(pg) -> None:
    files = [EX / "MS2-15min.mzML", EX / "MS2-60min.mzML"]
    _load(pg, files)
    sp = "E.panels.find(p => p.tab === 'ms2' && p.type === 'spec')"
    wait_for_js(pg, f"!!{sp}", 60000)
    c = pg.evaluate(f"(() => {{ const p = {sp}; p.el.scrollIntoView({{block: 'center'}}); const q = p.cv.getBoundingClientRect(); return {{x: q.left + q.width * 0.5, y: q.top + q.height * 0.3}}; }})()")
    pg.mouse.click(c["x"], c["y"], button="right")
    pg.locator('#ctx [data-azione="menu.more"]').click()
    pg.locator('#ctx [data-azione="spec.compare"]').filter(has_text="Compare with another MS2 spectrum").click()
    wait_for_js(pg, "document.querySelector('#spcmp') && document.querySelector('#spcmp').open")
    # the two example files share no precursor, so B is the same ion of the same file over the whole peak (A is the one scan at the apex)
    pg.select_option("#spcmp [data-s=b] select[data-f=file]", label="MS2-15min")
    pg.select_option("#spcmp [data-s=b] select[data-f=prec]", "229.1")
    pg.fill("#spcmp [data-s=b] [data-f=rt0]", "6.8")
    pg.fill("#spcmp [data-s=b] [data-f=rt1]", "7.4")
    pg.click("#spcmp-go")
    wait_for_js(pg, "document.querySelector('#spcmp-out .cos')", 60000)
    pg.evaluate("document.querySelector('#spcmp').scrollIntoView({block: 'start'})")
    _shot(pg, "ms2-compare.png", whole=True)


SHOTS = {"hr-table": shot_table, "hr-blank": shot_blank, "hr-pca": shot_pca, "hr-kendrick": shot_kendrick, "hr-pfas": shot_pfas, "ms2-compare": shot_compare}
