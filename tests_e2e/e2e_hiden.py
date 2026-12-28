"""A Hiden MASsoft run (invented numbers, written here) opens on the site as one sample from its `.dat`, `.scn` and `.exp`: a trace for each parked mass, a spectrum for each sweep. A `.dat` or a `.scn` alone is told
what it lacks (imzml-pair.js, shell.js, lettore-esterno.js; docs/agenti/small-formats.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/imzml-pair.js, mzlab/web/lettore-esterno.js, mzlab/web/lettori-modulo.js, crates/mzlab-lettori/src/hiden.rs
import os, shutil, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

MARK = b"\x3a\x01\x01\0\0"
text = lambda t: struct.pack("<I", len(t)) + t.encode()
SCANS = [("Neon", 20, 20, .01), ("", 10, 11, .25)]
scn = MARK + b"SCAN1"
for k, (_, a, b, st) in enumerate(SCANS):
    scn += b"[" + (text("TApexScan") + struct.pack("<I", 16) if k == 0 else text("TScan")) + struct.pack("<I", 7) + text("SaveScanDev:,") + text("")
    scn += struct.pack("<I10d8I", 100 + k, a, b, st, 1.5, 1, 250, 200, -7, -7, -13, 0, 1, 0, 1, 1, 1, 4, 1) + text("mass") + struct.pack("<2I", 1, 4001) + text("SEM") + struct.pack("<I", int(k + 1 < len(SCANS)))
for name, *_ in reversed(SCANS):
    scn += text(name) + struct.pack("<2Id5I", 8, 0, -7, 4, 1, 1, 1, 3) + b"]"
dat, exp = MARK, ""
for c in range(4):
    exp += "".join(f"{n:<15}" for n in (105, 5, len(dat), 5, 5, 1, 50))
    for t, v in ((600, [c + .125]), (3000, [0, 1, c + 4, 1, 0])):
        dat += b"V1" + struct.pack("<2Id2IdI", 1, 4, 0, 3755387045 + 6 * c, 2458851, 6000 * c + t, len(v)) + struct.pack(f"<{len(v)}d", *v)
d = Path(tempfile.mkdtemp(prefix="e2e_hiden_"))
for name, body in (("gas.dat", dat), ("gas.scn", scn), ("gas.exp", exp.encode()), ("lone.dat", dat), ("list.scn", scn)):
    (d / name).write_bytes(body)

r = Run(port=free_port(), wd="/tmp/wd_hiden")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def together():
            pg.set_input_files("#pick", [str(d / n) for n in ("gas.exp", "gas.scn", "gas.dat")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 1", timeout=120000)
            f = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans])"); assert f == [["gas.mzML", 4]], f
            assert not pg.evaluate("(ST.methods || []).length"), "the .exp is no method"
        step("the files are one sample with a spectrum for each sweep", together)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=1')).json()))()")
            assert max(s.get("py", s.get("y", []))) == 5, s
        step("the values of a sweep are read", points)
        for name, lacks in (("lone.dat", ".scn"), ("list.scn", ".dat")):
            def alone():
                pg.set_input_files("#pick", str(d / name))
                pg.wait_for_function(f"UPBUSY === 0 && document.body.innerText.includes('was opened without its {lacks}')", timeout=60000)
                assert pg.evaluate("ST.files.length") == 1
            step(f"{name} alone is told what it lacks", alone)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
