"""A run of a TOFWERK analyser, one `.h5` of TofDaq (invented numbers, `tests/hdf5_fixtures.py`), opens on the site as a native sample: the module `aperti` alone reads it, a measured buffer is one
spectrum, and a `.h5` of another program is told (lettori-famiglie.js; docs/agenti/tofwerk.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/formati-noti.js, crates/mzlab-lettori/src/tofwerk
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

RUN = ROOT / "crates" / "mzlab-lettori" / "tests" / "data" / "hdf5" / "synth.h5"
d = Path(tempfile.mkdtemp(prefix="e2e_tofwerk_"))
shutil.copy(RUN, d / "tof.h5")
shutil.copy(RUN.with_name("not_mzmlb.h5"), d / "other.h5")

r = Run(port=free_port(), wd="/tmp/wd_tofwerk")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []; pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori" in q.url and q.url.endswith(".wasm") else None)
        def opens():
            pg.set_input_files("#pick", str(d / "tof.h5"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length > 0", timeout=120000)
            assert all("/aperti/" in u for u in asked), asked
            got = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans])")
            assert sum(n for _, n in got) == 5, got
            assert pg.evaluate("(async () => (await window.MZLAB_RUST_READY).isNative(ST.files[0].name))()")
        step("the run is a native sample of five buffers", opens)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=0')).json()))()")
            assert [y for y in s["py"] if y] == [1, 10, 2.5, 4], s
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=1')).json()))()")
            assert [y for y in s["py"] if y] == [2, 20, 2.5, 4] and s["level"] == 1, s
        step("a buffer has its own samples", points)
        def other():
            pg.set_input_files("#pick", str(d / "other.h5"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('This .h5 file cannot be read')", timeout=60000)
        step("a file of another program is told", other)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
