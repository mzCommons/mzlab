"""A DDA scan key also exists as a different acquisition number. Compare the window, workbook and CLI."""
# covers: mzlab/web/libreria-finestra.js, mzlab/web/libreria-review.js
import json
import re
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from playwright.sync_api import sync_playwright

from cli_cmd import cli_command
from lib import Run, free_port, xlsx_rows
from lib_hr import load
import dati_sintetici as ds


def check(pg, folder):
    src = folder / "offset.mzML"
    ds.hr_dda(src, np.random.default_rng(31), "exploris")
    # Keep precursor references consistent with their scan numbers.
    src.write_text(re.sub(r"scan=(\d+)", lambda m: "scan=" + str(int(m[1]) + 3), src.read_text()))
    load(pg, [src], 4000, 2)
    pg.wait_for_function("E.panels.some(p=>p.type==='spec' && p.duo!=null && DDA.ready(p.k))", timeout=60000)
    sid, no = pg.evaluate("""async () => {
        const p=E.panels.find(p=>p.type==='spec' && p.duo!=null), d=DDA.ready(p.k);
        window.panel2=E.panels.find(x=>x.id===p.duo);
        const j=d.sid.findIndex((s,i)=>s!==d.no[i] && d.no.includes(s));
        if(j<0) throw Error("need overlapping scan numbers");
        await DDA.selectMs2(panel2,d.sid[j]);
        return [d.sid[j],d.no[j]];
    }""")
    pg.wait_for_function("sid=>panel2._a?.data?.[0]?.d?.scan?.sid===sid && LIB.queryOf(panel2)?.peaks.length>1", arg=sid)
    prec, peaks = pg.evaluate("()=>{const q=LIB.queryOf(panel2);return [q.prec,q.peaks]}")
    msp = f"Name: Control\nPrecursorMZ: {prec}\nIon_mode: Positive\nNum Peaks: {len(peaks)}\n"
    msp += "".join(f"{m}\t{i}\n" for m, i in peaks) + "\n"
    pg.evaluate("LIB.open()")
    pg.set_input_files("#lib-file", {"name": "control.msp", "mimeType": "text/plain", "buffer": msp.encode()})
    pg.wait_for_selector("#lib-list [data-rm]")
    pg.click("#lib-x")
    pg.evaluate("LIB.whatIs(panel2)")
    pg.wait_for_selector("#lw-list tbody tr")
    header = pg.inner_text("#libwhat .lw-head")
    assert re.search(rf"Scan {no}\b", header), (header, sid, no)
    assert pg.evaluate("panel2.sid") == sid
    pg.click("#lw-dl summary")
    with pg.expect_download() as download:
        pg.click("#lw-xlsx")
    dest = folder / "report.xlsx"
    download.value.save_as(dest)
    fields = {row[0][1]: row[1][1] for row in xlsx_rows(dest, 3) if len(row) >= 2}
    assert int(fields["scan"]) == no

    def scan(number):
        args = cli_command() + ["spectrum", "get", str(src), "--scan", str(number), "--ms-level", "2"]
        return json.loads(subprocess.check_output(args))["evidence"]["scan"]

    assert scan(no)["scan_id"] == sid and scan(sid)["scan_id"] != sid
    pg.click("#lw-x")
    pg.evaluate("()=>{const q=LIB.queryOf(panel2);q.sid=panel2.sid;return LIB.whatIs(panel2,q)}")
    assert f"Internal ID {sid}" in pg.inner_text("#libwhat .lw-head")


with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
    run = Run(port=free_port(), wd=str(Path(tmp) / "browser"))
    try:
        check(run.page(pw), Path(tmp))
        print("OK acquisition number in the library window, workbook and CLI")
    finally:
        run.close()
