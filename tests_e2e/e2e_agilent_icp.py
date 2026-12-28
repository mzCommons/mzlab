"""An ICP-MS batch of Agilent (`.b`, a `.d` for each sample, invented counts) dropped on the site: every run is a sample with a trace for each element in counts per second, and the run
of a triple quadrupole has its pairs of masses, which lie in a file beside `AcqData` (docs/agenti/agilent-icp.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/agilent-d.js, tools/agilent_sintetico.py, crates/mzlab-core/src/agilent/icp.rs
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))
from agilent_sintetico import write_icp
step = steps = Steps()

d = Path(tempfile.mkdtemp(prefix="e2e_icp_")) / "batch.b"
write_icp(d, "001.d"); write_icp(d, "002.d", sweeps=2); write_icp(d, "003.d", pairs=True)
(d / "BatchLog.csv").write_text(
    '#,Sample Name,File Name\n1,"sample, third",C:\\batch.b\\003.d\n2,first,001.d\n3,second,002.d\n',
    encoding="utf-8-sig",
)
order = ["003.mzML", "001.mzML", "002.mzML"]

r = Run(port=free_port(), wd="/tmp/wd_icp")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def drop():
            pg.set_input_files("#pickdir", str(d))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 3", timeout=120000)
            assert pg.evaluate("ST.files.map(f => f.name)") == order
            f = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans || 0]).sort()"); assert f == [["001.mzML", 0], ["002.mzML", 2], ["003.mzML", 0]], f
        step("the three runs of the batch are three samples", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 3 && E.pending.length === 0", timeout=120000)
            assert pg.evaluate("E.files.map(f => f.file)") == order
            k = pg.evaluate("E.files.findIndex(f => f.file === '001.mzML')")
            tic = pg.evaluate("(async k => (await (await fetch('api/chrom?k=' + k + '&level=1')).json()))", k)
            assert len(tic["y"]) == 12 and max(tic["y"]) == 60000, tic   # 6000 counts in 0.1 s
        step("the TIC is in counts per second", opens)
        def named():
            seen = pg.evaluate("(async () => { const out = {}; for (const [k, f] of E.files.entries()) out[f.file] = JSON.stringify(await (await fetch('api/channels?k=' + k)).json()); return out; })()")
            assert "SIM 75" in seen["001.mzML"] and "As" in seen["001.mzML"], seen["001.mzML"][:800]
            assert "75→91" in seen["003.mzML"], seen["003.mzML"][:800]
        step("a trace has its element, and its pair of masses", named)
finally:
    r.close(); r.report(); shutil.rmtree(d.parent, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
