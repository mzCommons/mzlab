"""Search a whole DIA window, then a selected survey peak, without carrying the choice to the next selection."""
# covers: mzlab/web/libreria-finestra.js, mzlab/web/dda.js, mzlab/web/libreria.js
import tempfile
from pathlib import Path

import numpy as np
from lib import Run, free_port, sync_playwright, xlsx_rows
from lib_hr import load
from synthetic_data_series import dia


def check(pg, folder):
    src = folder / "windows.mzML"
    dia(src, np.random.default_rng(67))
    load(pg, [src], 6000, 1)
    pg.wait_for_function("E.panels.some(p=>p.type==='spec' && p.duo!=null && DDA.ready(p.k))", timeout=60000)
    pg.evaluate("""async () => {
        const p=E.panels.find(p=>p.type==='spec' && p.duo!=null), d=DDA.ready(p.k);
        window.panel2=E.panels.find(x=>x.id===p.duo);
        window.eventId=d.sid[5];
        await DDA.selectMs2(panel2,eventId);
    }""")
    pg.wait_for_function("LIB.queryOf(panel2)?.peaks.length>=3")
    q = pg.evaluate("()=>{const {peaks,isolation}=LIB.queryOf(panel2);return {peaks,isolation}}")
    assert q["isolation"]["source"] == "window_center", q
    data = ""
    for name, mass in [("Inside", 364.4), ("Centre", 367.5), ("Outside", 391)]:
        data += f"Name: {name}\nPrecursorMZ: {mass}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: {len(q['peaks'])}\n"
        data += "".join(f"{m}\t{i}\n" for m, i in q["peaks"]) + "\n"
    pg.evaluate("LIB.open()")
    pg.set_input_files("#lib-file", {"name": "control.msp", "mimeType": "text/plain", "buffer": data.encode()})
    pg.wait_for_selector("#lib-list [data-rm]")
    pg.click("#lib-x")
    pg.evaluate("LIB.whatIs(panel2)")
    pg.wait_for_selector("#lw-list tbody tr")
    rows = pg.inner_text("#lw-list")
    assert "Inside" in rows and "Centre" in rows and "Outside" not in rows, rows
    assert "Select a peak in MS¹" in pg.inner_text("#lw-verdict") and not pg.locator("#lv-dec").count()
    # the distance from the centre of the window is no mass error
    assert set(pg.locator("#lw-list tbody tr td:nth-child(5)").all_inner_texts()) == {"–"}, rows
    pg.get_by_text("Fragment XIC · all MS² windows", exact=False).first.click()
    pg.wait_for_selector("#lw-detail details canvas")
    pg.click("#lw-dl summary")
    with pg.expect_download() as download:
        pg.click("#lw-xlsx")
    dest = folder / "result.xlsx"
    download.value.save_as(dest)
    meta = {r[0][1]: r[1][1] for r in xlsx_rows(dest, 3) if len(r) > 1 and r[1]}
    assert meta["acquisition"] == "DIA" and meta["precursor_source"] == "window_center", meta
    assert meta["window_lo"] == "345" and meta["window_hi"] == "390" and not meta.get("precursor"), meta
    pg.click("#lw-x")
    pg.evaluate("DDA.selectMs2(panel2,eventId,{ms1Mz:364.4})")
    pg.wait_for_function("LIB.queryOf(panel2)?.prec===364.4")
    pg.evaluate("LIB.whatIs(panel2)")
    pg.wait_for_selector("#lw-list tbody tr")
    rows = pg.inner_text("#lw-list")
    assert "Inside" in rows and "Centre" not in rows, rows
    assert "This window holds the fragments of every ion" in pg.inner_text("#libwhat")
    pg.click("#lw-x")
    pg.evaluate("DDA.selectMs2(panel2,eventId)")
    pg.wait_for_function("LIB.queryOf(panel2)?.isolation?.source==='window_center'")
    # «Identify all»: the same whole window, a name with its similarity and no level
    pg.evaluate("LIB.identifyAll(panel2.k)")
    pg.wait_for_selector("#li-list tr.row", timeout=60000)
    cells = pg.locator("#li-list tr.row").first.locator("td").all_inner_texts()
    assert any("Inside" in c or "Centre" in c for c in cells) and cells[8] == "" and cells[9] == "–", cells
    pg.click("#lw-x")
    assert pg.evaluate('LIB.isolationQuery({acq:["DIA"]},345,381,367.5).search_mz') == 363
    assert pg.evaluate('LIB.isolationQuery({acq:["DDA"]},364,365,364.4).search_mz') == 364.4


with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
    run = Run(port=free_port(), wd=str(Path(tmp) / "browser"))
    try:
        check(run.page(pw), Path(tmp))
        print("OK DIA window, selected MS1 peak, fragment trace and workbook")
    finally:
        run.close()
