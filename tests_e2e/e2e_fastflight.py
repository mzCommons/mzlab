"""A run of the first JEOL AccuTOF, `.FFC` with `.FFT` and the `.mzcal` a user writes (invented numbers, written here), opens on the site as one sample; without the calibration only its chromatograms are read
and the row says so; the index alone is told what it lacks (imzml-pair.js, shell.js, lettore-esterno.js; docs/agenti/fastflight.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/imzml-pair.js, mzlab/web/nativo.js, mzlab/web/lettore-esterno.js, crates/mzlab-lettori/src/fastflight/mod.rs
import os, shutil, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

ZERO, COUNTS = 300000, {40: 200, 41: 900, 42: 300}
words = lambda *w: b"".join(struct.pack("<I", v)[:3] for v in w)
def spectrum(clock):
    body = [clock, 0xFF8000, 0, 0xFF0000, clock, *(ZERO + COUNTS.get(c, 0) for c in range(1, 100)), 1400, 0]
    return words(0xFFFFFF, 0xFF0000 | 0xC000 | len(body) + 2, *body)
ONE = len(spectrum(0)); HEAD = 64
fft = bytes(HEAD) + b"".join(spectrum(400 * k) for k in (1, 2, 3))
ffc = struct.pack("<i", 3600) + b"".join(struct.pack("<iiiqqq", 0, 400 * (k + 1), ONE, 1400, HEAD + k * ONE, 0) for k in range(3))
d = Path(tempfile.mkdtemp(prefix="e2e_fastflight_"))
for stem in ("Whole", "Bare", "Lone"):
    (d / f"{stem}.FFC").write_bytes(ffc)
    if stem != "Lone": (d / f"{stem}.FFT").write_bytes(fft)
(d / "Whole.mzcal").write_text("polynomial 0.0001 0.1 25\n")

r = Run(port=free_port(), wd="/tmp/wd_fastflight")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def together():
            pg.set_input_files("#pick", [str(d / n) for n in ("Whole.mzcal", "Whole.FFT", "Whole.FFC")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 1", timeout=120000)
            f = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans])"); assert f == [["Whole.mzML", 3]], f
        step("the three files are one sample of three spectra", together)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=0')).json()))()")
            y = s.get("py", s.get("y", [])); assert max(y) == 900, s
        step("its counts are above the constant of the digitizer", points)
        def bare():
            pg.set_input_files("#pick", [str(d / n) for n in ("Bare.FFC", "Bare.FFT")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2 && !!document.querySelector('[data-partial=\"3\"][title*=\"without a usable m/z calibration\"]')", timeout=120000)
        step("without a calibration the row says that the spectra are left out", bare)
        def alone():
            pg.set_input_files("#pick", str(d / "Lone.FFC"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('was opened without its spectra')", timeout=60000)
            assert pg.evaluate("ST.files.length") == 2
        step("an index alone is told what it lacks", alone)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
