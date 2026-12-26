"""The runs of the isotope-ratio and of the sector field ICP instruments of Thermo (invented numbers, the writers below) open on the site: the modules `traces` and `thermo` convert them, each collector and
each mass has its trace with its unit, a cut run keeps its points, and another file with the same extension is refused (lettori-famiglie.js; docs/agenti/isodat.md, element-dat.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettori-modulo.js, mzlab/web/cartella-carica.js, crates/mzlab-lettori/src/isodat, crates/mzlab-lettori/src/element, crates/mzlab-lettori/src/tracerun.rs
import os, shutil, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

u = lambda *v: struct.pack(f"<{len(v)}I", *v)
text = lambda t: b"\xff\xfe\xff" + bytes([len(t)]) + t.encode("utf-16-le")
klass = lambda t: b"\xff\xff\x03\x00" + struct.pack("<H", len(t)) + t.encode()
OBJECT = b"\x2a\x80"
HEAD = u(3) + b"\x2f\x00"


def dxf(points=20):
    """One gas of three collectors: the points as acquired, and their masses."""
    table = b"".join(struct.pack("<fddd", 0.5 * (k + 1), 100 + k, 200 + k, 300 + k) for k in range(points))
    b = klass("CFileHeader") + HEAD + klass("CTimeObject") + HEAD + text("Date") * 2 + u(0, 1, 1600000000)
    b += text("OrigDataBlock") * 2 + u(0, 2, 1) + OBJECT + HEAD + text("") * 2 + u(0, 1, 1) + OBJECT + u(1, len(table))
    end = u(len(table), 0) + text("") + u(2, 1, 3, 1, 5) + text("CO2") + text("")
    for c, mz in enumerate((44.0, 45.0, 46.0)):
        end += OBJECT + HEAD + text("") + u(0, 4, c + 2) + struct.pack("<dd", mz, 1.0)
    return b, table, end + u(1, 2)


def dat(scans=6):
    """Two masses read by the counter, once in each scan."""
    b = bytearray("CHdrFile".encode("utf-16-le").ljust(746, b"\0"))
    for k in range(scans):
        h = [0] * 47
        h[:10] = [1, 24, 3, 13, 14, 15, 2, 188, 48, k + 1]; h[19] = 100 * (k + 1); h[27] = 300; h[31] = 200000; h[46] = 0x30002710
        for m, mz in enumerate((206.0, 208.0)):
            h += [2 << 28 | 205 << 18, 4 << 28 | int(205 * 200000 * 1000 / mz), 1 << 28 | 1 << 20 | 1000 * (m + 1) + k, 8 << 28]
        b += u(*h, 0xF0000000)
    struct.pack_into("<I", b, 16 + 4 * 39, scans); struct.pack_into("<I", b, 16 + 4 * 40, 1600000000)
    return bytes(b)


d = Path(tempfile.mkdtemp(prefix="e2e_isodat_"))
start, table, end = dxf()
(d / "run.dxf").write_bytes(start + table + end); (d / "icp.dat").write_bytes(dat()); (d / "cut.dxf").write_bytes(start + table[:28 * 12])
(d / "plan.dxf").write_bytes(b"  0\r\nSECTION\r\n  2\r\nHEADER\r\n" * 40)

r = Run(port=free_port(), wd="/tmp/wd_isodat")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def drop():
            pg.set_input_files("#pick", [str(d / "run.dxf"), str(d / "icp.dat")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2", timeout=120000)
            f = pg.evaluate("ST.files.map(f => f.name).sort()"); assert f == ["icp.mzML", "run.mzML"], f
        step("the two runs are two samples", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.mrm canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            got = pg.evaluate("E.files.map(f => [f.file, f.chromatograms]).sort()"); assert got == [["icp.mzML", 2], ["run.mzML", 3]], got
        step("each collector and each mass is a trace", opens)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.dxf"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 3", timeout=60000)
            assert "cut.mzML" in pg.evaluate("ST.files.map(f => f.name)")
        step("a cut run opens with its points", cut)
        def drawing():
            pg.set_input_files("#pick", str(d / "plan.dxf"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('plan.dxf')", timeout=60000)
            assert pg.evaluate("ST.files.length") == 3
        step("a drawing with the same extension is refused", drawing)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"traces", "thermo"}, fams
        step("only the modules traces and thermo were downloaded", module)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
