"""A package of Waters UNIFI (`.uep`, invented numbers) opens on the site as native samples, one for each injection: the module `misc` alone reads it, the trace is the total of the scans, a cut copy opens and
says it is cut, and one with ion mobility is told (lettori-famiglie.js; docs/agenti/waters-uep.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/formati-noti.js, crates/mzlab-lettori/src/uep
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

from uep_fixture import SCANS, package, value

d = Path(tempfile.mkdtemp(prefix="e2e_uep_"))
(d / "two.uep").write_bytes(package())
one = package(("Alone",))
(d / "cut.uep").write_bytes(one[:one.index(b"<index>")]); (d / "drift.uep").write_bytes(package(("Mobility",), 200))

r = Run(port=free_port(), wd="/tmp/wd_uep")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []; pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori" in q.url and q.url.endswith(".wasm") else None)
        def opens():
            pg.set_input_files("#pick", str(d / "two.uep"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2", timeout=120000)
            assert asked and all("/misc/" in u for u in asked), asked
            got = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans]).sort()"); assert got == [["Earlier.mzML", SCANS], ["Later.mzML", SCANS]], got
            assert pg.evaluate("(async () => (await window.MZLAB_RUST_READY).isNative(ST.files[0].name))()")
        step("each injection of a package is a native sample", opens)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            for k in (0, 1):
                s = pg.evaluate("(async k => (await (await fetch('api/scan?k=' + k + '&sid=2')).json()))", k)
                assert [y for y in s.get("py", s.get("y", [])) if y] == [100, value(2), 100], s
                tic = pg.evaluate("(async k => (await (await fetch('api/chrom?k=' + k + '&level=1')).json()))", k)
                assert tic["y"] == [value(i) + 200 for i in range(SCANS)], tic
        step("the spectra and the trace are those of the package", points)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.uep"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 3", timeout=60000)
            chip = pg.locator("abbr[data-partial]"); chip.first.wait_for(timeout=20000)
            assert chip.count() == 1 and "the file ends early" in chip.get_attribute("title"), chip.all_inner_texts()
        step("a cut package opens, and it is said", cut)
        def told():
            pg.set_input_files("#pick", str(d / "drift.uep"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('channels that mzLab cannot read yet')", timeout=60000)
        step("a package with drift times is told", told)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
