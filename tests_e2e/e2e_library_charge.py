"""A higher-charge library spectrum remains visible without blocking a compatible match."""
# covers: mzlab/web/libreria-finestra.js, mzlab/web/libreria-worker.js, crates/mzlab-lib/
import tempfile
from pathlib import Path

import numpy as np
from playwright.sync_api import sync_playwright

from lib import Run, free_port, xlsx_rows
from lib_hr import load
import dati_sintetici as ds


def check(pg, folder):
    src = folder / "ions.mzML"
    ds.hr_dda(src, np.random.default_rng(31), "exploris")
    load(pg, [src], 4000, 2)
    pg.wait_for_function("E.panels.some(p=>p.type==='spec' && p.duo!=null && DDA.ready(p.k))", timeout=60000)
    pg.evaluate("""async () => {
        const p=E.panels.find(p=>p.type==='spec' && p.duo!=null), d=DDA.ready(p.k);
        window.panel2=E.panels.find(x=>x.id===p.duo);
        window.charges=d.z; window.idx=d.z.findIndex(z=>z===1);
        await DDA.selectMs2(panel2,d.sid[idx]);
    }""")
    pg.wait_for_function("LIB.queryOf(panel2)?.peaks.length>=6")
    prec, peaks = pg.evaluate("()=>{const q=LIB.queryOf(panel2);return [q.prec,q.peaks]}")
    data = ""
    for name, adduct in [("Double", "[M+2H]2+"), ("Single", "[M+H]+")]:
        data += f"Name: {name}\nPrecursorMZ: {prec}\nIon_mode: Positive\nPrecursor_type: {adduct}\nInChIKey: {name[0] * 14}-UHFFFAOYSA-N\nNum Peaks: {len(peaks)}\n"
        data += "".join(f"{m}\t{i}\n" for m, i in peaks) + "\n"
    pg.evaluate("LIB.open()")
    pg.set_input_files("#lib-file", {"name": "ions.msp", "mimeType": "text/plain", "buffer": data.encode()})
    pg.wait_for_selector("#lib-list [data-rm]")
    pg.click("#lib-x")
    pg.evaluate("LIB.whatIs(panel2)")
    pg.wait_for_selector("#lw-list tbody tr")
    rows = pg.inner_text("#lw-list")
    verdict = pg.inner_text("#lw-verdict")
    assert "Charge mismatch" in rows and "file 1, library 2" in rows, rows
    assert "Single" in verdict and "L2a" in verdict, verdict
    pg.click("#lw-dl summary")
    with pg.expect_download() as download:
        pg.click("#lw-xlsx")
    dest = folder / "result.xlsx"
    download.value.save_as(dest)
    head, *data_rows = xlsx_rows(dest)
    records = {r[1][1]: {k[1]: v[1] if v else None for k, v in zip(head, r)} for r in data_rows}
    assert records["Double"]["Charge check"] == "mismatch" and records["Double"]["Library charge"] == 2
    assert records["Single"]["File charge"] == 1 and records["Single"]["Charge check"] == "same"
    assert records["Double"]["Entropy"] == records["Single"]["Entropy"]
    assert records["Single"]["Proposed level"] == "2a" and not records["Double"]["Proposed level"]
    pg.click("#lw-x")
    pg.evaluate("()=>{charges[idx]=null;return LIB.whatIs(panel2)}")
    pg.wait_for_selector("#lw-list tbody tr")
    assert "Charge not known" in pg.inner_text("#lw-list")
    verdict = pg.inner_text("#lw-verdict")
    assert "L3a" in verdict and "isomers" not in verdict, verdict


with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
    run = Run(port=free_port(), wd=str(Path(tmp) / "browser"))
    try:
        check(run.page(pw), Path(tmp))
        print("OK charge mismatch, unknown charge, level and workbook")
    finally:
        run.close()
