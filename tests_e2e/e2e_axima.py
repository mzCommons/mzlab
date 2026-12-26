"""A spectrum of a Shimadzu Axima, `.run` with `.raw` and `.cal` (invented numbers, written here), opens on the site as one sample from the three files; a `.run` or a `.raw` alone is told what it lacks
(imzml-pair.js, shell.js, lettore-esterno.js; docs/agenti/axima-run.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/imzml-pair.js, mzlab/web/nativo.js, mzlab/web/lettore-esterno.js, crates/mzlab-lettori/src/axima.rs
import os, shutil, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

LINES = "Kratos MALDI {}\r\n<No file path>\r\n2020-01-02 04:04:05\r\n"
settings = bytearray(0x7000)
for at, v in ((0x3E2, b"Axima Test"), (0x4C3, struct.pack("<I", 6000)), (0x7BB, struct.pack("<f", -1)), (0x6B00, b"positive\0")):
    settings[at:at + len(v)] = v
COUNTS = [1, 20, 90, 30, 2]
raw = struct.pack("<9I", 3000, 1 << 31 | 5, *COUNTS, 2995, 1 << 31)
curve = struct.pack("<12d", 1e-5, 0.05, 1, 1, 0, 0, 450, 500, 0, 0, 1, 1000)
d = Path(tempfile.mkdtemp(prefix="e2e_axima_"))
for name, body in (("Spot.run", LINES.format("Run File 13").encode() + settings), ("Spot.raw", raw),
                   ("Spot.cal", LINES.format("Mass Calibration File 16").encode() + bytes([3, 2, 0, 0, 0, 4, 0, 0, 0]) + curve * 2)):
    (d / name).write_bytes(body)
(d / "Lone.run").write_bytes((d / "Spot.run").read_bytes())
(d / "Counts.raw").write_bytes(raw)

r = Run(port=free_port(), wd="/tmp/wd_axima")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def together():
            pg.set_input_files("#pick", [str(d / n) for n in ("Spot.cal", "Spot.raw", "Spot.run")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 1", timeout=120000)
            f = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans])"); assert f == [["Spot.mzML", 1]], f
        step("the three files are one sample of one spectrum", together)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=0')).json()))()")
            y = [v for v in s.get("py", s.get("y", [])) if v]; assert y == COUNTS or max(y) == 90, s
        step("its counts are read", points)
        def alone():
            pg.set_input_files("#pick", str(d / "Lone.run"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('was opened without .raw, .cal')", timeout=60000)
            assert pg.evaluate("ST.files.length") == 1
        step("a .run alone is told what it lacks", alone)
        def counts_alone():
            pg.set_input_files("#pick", str(d / "Counts.raw"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('was opened without .run, .cal')", timeout=60000)
            assert pg.evaluate("ST.files.length") == 1
        step("so is a .raw alone", counts_alone)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
