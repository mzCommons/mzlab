"""An ion-mobility run of MOBILion, one `.mbi` file (HDF5, invented numbers, `tests/hdf5_fixtures.py`), opens on the site as a native sample: the module `aperti` alone reads it, the frames with collision
energy are MS2, a frame has the counts of all its scans, and a cut copy is told (lettori-famiglie.js; docs/agenti/mobilion-mbi.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/formati-noti.js, crates/mzlab-lettori/src/mbi
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

RUN = ROOT / "crates" / "mzlab-lettori" / "tests" / "data" / "hdf5" / "synth.mbi"
d = Path(tempfile.mkdtemp(prefix="e2e_mbi_"))
shutil.copy(RUN, d / "ims.mbi")
(d / "cut.mbi").write_bytes(RUN.read_bytes()[:3000])

r = Run(port=free_port(), wd="/tmp/wd_mbi")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []; pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori" in q.url and q.url.endswith(".wasm") else None)
        def opens():
            pg.set_input_files("#pick", str(d / "ims.mbi"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length > 0", timeout=120000)
            assert all("/aperti/" in u for u in asked), asked
            got = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans])")
            assert sum(n for _, n in got) == 3 or got == [["ims.mzML", 3]], got
            assert pg.evaluate("(async () => (await window.MZLAB_RUST_READY).isNative(ST.files[0].name))()")
        step("the run is a native sample of three frames", opens)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=0')).json()))()")
            assert [y for y in s["py"] if y] == [2, 9, 1, 3, 10, 1], s
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=1')).json()))()")
            assert [y for y in s["py"] if y] == [7, 14] and s["level"] == 2, s
        step("a frame has the counts of all its scans", points)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.mbi"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('This .mbi file cannot be read')", timeout=60000)
        step("a cut file is told", cut)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
