"""Search a whole DIA window, then a selected survey peak, without carrying the choice to the next selection."""
# covers: mzlab/web/libreria-finestra.js, mzlab/web/dda.js, mzlab/web/libreria.js, mzlab/web/libreria-match.js, mzlab/web/ident-pannello.js, mzlab/web/ident-assign.js, mzlab/web/spettro-ident.js, mzlab/web/libreria-corpo.js
import tempfile
from pathlib import Path

import numpy as np
from lib import Run, free_port, sync_playwright, wait_for_js, xlsx_rows
from lib_hr import load
from synthetic_data_series import dia

ORBITRAP = '<componentList count="1"><analyzer order="1"><cvParam cvRef="MS" accession="MS:1000484" name="orbitrap" value=""/></analyzer></componentList></instrumentConfiguration>'


def open_window(pg, src):
    """The MS2 scan of the 345-390 window on show in its panel; its query."""
    load(pg, [src], 6000, 1)
    pg.wait_for_function("E.panels.some(p=>p.type==='spec' && p.duo!=null && DDA.ready(p.k))", timeout=60000)
    pg.evaluate("""async () => {
        const p=E.panels.find(p=>p.type==='spec' && p.duo!=null), d=DDA.ready(p.k);
        window.panel2=E.panels.find(x=>x.id===p.duo);
        window.eventId=d.sid[5];
        await DDA.selectMs2(panel2,eventId);
    }""")
    # selectMs2 returns before the new scan is drawn: until then the query still holds the peaks of the scan before it
    pg.wait_for_function("panel2._a?.data?.[0]?.d?.scan?.sid===eventId && LIB.queryOf(panel2)?.peaks.length>=3")
    return pg.evaluate("()=>{const {peaks,isolation}=LIB.queryOf(panel2);return {peaks,isolation}}")


def entries(q, names):
    peaks = "".join(f"{m}\t{i}\n" for m, i in q["peaks"])
    return "".join(f"Name: {name}\nPrecursorMZ: {mass}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: {len(q['peaks'])}\n{peaks}\n" for name, mass in names)


def tab_and_header(pg, folder):
    """The Libraries tab and the quick answer of the spectrum header search the same window as «What is it?», with no mass error and no level."""
    src = folder / "hr.mzML"
    dia(src, np.random.default_rng(67))
    src.write_text(src.read_text().replace("</instrumentConfiguration>", ORBITRAP, 1))
    q = open_window(pg, src)
    add = "async text=>{await LIB.call('add',{file:new File([text],text.split('\\n')[0].slice(6)+'.msp')})}"
    chip = "panel2.el.querySelector('.hd [data-a=libid]').textContent"
    pg.evaluate(add, entries(q, [("Inside", 364.4), ("Outside", 391)]))
    wait_for_js(pg, chip + ".includes('Inside')")      # the centre is 367.5: a search of the centre alone finds nothing here
    pg.evaluate(add, entries(q, [("Centre", 367.5)]))
    pg.evaluate("setActive(panel2);BARRA.setTab('idn')")
    pg.wait_for_selector("#idn-go[aria-disabled=false]")
    head = pg.inner_text("#hri-body")
    assert "345–390" in head and "367.5" not in head and "Select a peak in MS¹" in head, head
    assert not pg.locator(".idn-mode").is_visible(), "no precursor, no analogue search"
    pg.click("#idn-go")
    pg.wait_for_selector("#idn-res tbody tr")
    rows = pg.locator("#idn-res tbody tr").all_inner_texts()
    assert len(rows) == 2 and "Inside" in "".join(rows) and "Centre" in "".join(rows), rows
    assert not any("Δ" in r for r in rows), rows
    assert pg.locator("#idn-assign").count() == 1 and pg.locator("#idn-lvl").count() == 0, "a similarity has no level"
    # a peak chosen in the survey is a precursor again: its own window, the mass error and a level
    pg.evaluate("DDA.selectMs2(panel2,eventId,{ms1Mz:364.4})")
    wait_for_js(pg, "document.querySelector('#hri-body').innerText.includes('m/z 364.4000') && document.querySelector('#idn-res')?.getAttribute('aria-busy')==='false' && document.querySelectorAll('#idn-res tbody tr').length===1")
    row = pg.inner_text("#idn-res tbody tr")
    assert "Inside" in row and "Δ 0.0 ppm" in row and pg.locator("#idn-lvl").count() == 1, row
    wait_for_js(pg, chip + ".includes('Inside')")


def check(pg, folder):
    src = folder / "windows.mzML"
    dia(src, np.random.default_rng(67))
    q = open_window(pg, src)
    assert q["isolation"]["source"] == "window_center", q
    data = entries(q, [("Inside", 364.4), ("Centre", 367.5), ("Outside", 391)])
    pg.evaluate("LIB.open()")
    pg.set_input_files("#lib-file", {"name": "control.msp", "mimeType": "text/plain", "buffer": data.encode()})
    pg.wait_for_selector("#lib-list [data-rm]")
    pg.click("#lib-x")
    # the window of a unit-resolution file starts from the whole isolation window too
    pg.evaluate("LIB.searchFrom(panel2)")
    pg.wait_for_selector("#lr-body tr.row")
    found = pg.inner_text("#lr-body")
    assert pg.input_value("#lr-tol") == "22.5" and "Inside" in found and "Outside" not in found, found
    pg.click("#lr-x")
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
    for part, said in ((check, "selected MS1 peak, fragment trace and workbook"), (tab_and_header, "Libraries tab and quick answer of the header")):
        run = Run(port=free_port(), wd=str(Path(tmp) / part.__name__))
        try:
            part(run.page(pw), Path(tmp))
            print("OK DIA window,", said)
        finally:
            run.close()
