"""An infusion with MS1 scans only: the file is a direct infusion (no XIC, no precursor tree), it opens on the mean spectrum of the whole file, and the peak table says of
each ion in how many scans it is, how much it moves, its charge and its isotopes. An ordinary name keeps "Full Scan". Invented numbers."""
# covers: mzlab/web/spectrum-ions.js, mzlab/web/infusione.js
import sys, os, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from lib import *
from lib_hr import ds
OUT = HERE / "shots" / "infusion_ms1_tmp"; OUT.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng(11)
IONS = [(250.1734, 1e6), (251.1767, 1.4e5), (301.1410, 4e5)]
RARE = (412.2050, 2e5)          # in half of the scans


def scan(i):
    ions = IONS + ([RARE] if i % 2 == 0 else [])
    mz = np.array([m for m, _ in ions]) * (1 + rng.normal(0, 1.5e-6, len(ions)))
    return ds._spec(i, .02 * (i + 1), mz, np.array([a for _, a in ions]) * rng.normal(1, .05, len(ions)), filt="FTMS + p NSI Full ms [100.0000-600.0000]")


ds._write(OUT / "syringe_07.mzML", [scan(i) for i in range(60)], [])
shutil.copy(OUT / "syringe_07.mzML", OUT / "sofia_07.mzML")
SPEC = "E.panels.find(q => q.type === 'spec')"
TABLE = "[...document.querySelectorAll('.tp-pop tr')].map(r => [...r.cells].map(c => c.textContent))"


def opened(r, p, name):
    pg = r.page(p, viewport={"width": 1280, "height": 800})
    pg.set_input_files("#pick", str(OUT / name)); pg.click("text=Load data"); ready(pg, 120000)
    wait_for_js(pg, f"{SPEC}?._a?.data?.[0]?.d.mz.length", 60000)
    return pg


def table(pg):
    pg.evaluate(f"setActive({SPEC})"); wait_for_js(pg, f"!!AZIONI.btn({SPEC}, 'tabp')"); pg.locator("#pbar [data-a=tabp]").first.click()
    pg.wait_for_selector(".tp-pop tbody tr")


r = Run(port=free_port(), wd="/tmp/wd_infusion_ms1")
try:
    with sync_playwright() as p:
        pg = opened(r, p, "syringe_07.mzML")
        f = pg.evaluate("(() => { const f = E.files[0]; return [f.kind, INF.hasTree(f), I18N.t('inf.name'), TIPOF.why(f)]; })()")
        assert f == ["infusion", False, "Direct infusion", "named as infusion"], f
        wait_for_js(pg, f"{SPEC}._a.data[0].d.scans === 60")
        print("ok a file of MS1 scans named as an infusion opens on the mean of its 60 scans")

        pg.evaluate(f"setActive({SPEC})"); wait_for_js(pg, "!!document.querySelector('#pbar [data-a=xicb]')")
        assert pg.evaluate("document.querySelector('#pbar [data-a=xicb]').disabled"), "an infusion has no XIC"
        table(pg); wait_for_js(pg, "document.querySelectorAll('.tp-pop th').length === 7", 30000)
        head, *rows = pg.evaluate(TABLE)
        assert head[3:] == ["Scans (of 60)", "RSD (%)", "Charge", "Isotope"], head
        assert [x[3] for x in rows] == ["60", "60", "60", "30"], rows
        assert [x[5:] for x in rows] == [["1", "M"], ["1", "M+1"], ["", ""], ["", ""]], rows
        assert float(rows[2][4]) < 10 < 90 < float(rows[3][4]), rows
        box = pg.evaluate("(() => { const e = document.querySelector('.tp-pop'), s = e.querySelector('.tp-sc'); return [e.getBoundingClientRect().right <= innerWidth, s.scrollWidth <= s.clientWidth + 1]; })()")
        pg.screenshot(path=str(HERE / "shots" / "infusion_ms1_table.png"))
        assert box == [True, True], box
        with pg.expect_download() as dl: pg.click(".tp-pop [data-f=csv]")
        text = open(dl.value.path(), encoding="utf-8-sig").read()
        assert "Scans (of 60)" in text.splitlines()[0] and text.splitlines()[4].split(",")[3] == "30", text
        print("ok the peak table of the mean has a row per ion with its scans, spread, charge and isotope; the CSV too")

        pg = opened(r, p, "sofia_07.mzML")
        assert pg.evaluate("E.files[0].kind") == "full"
        print("ok a word that only contains «fia» is not an infusion")
        assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
finally: r.close()
