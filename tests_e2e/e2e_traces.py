"""Runs of an LC or a GC without mass spectra (invented numbers, written below) open on the site: each file is a sample with no scans whose traces are drawn, a diode array has its map and its UV spectra,
a Chromeleon backup is a sample for each injection, a cut file opens with what it has and its row says so (shell.js SITE_NAT, lettore-esterno.js, agilent-d.js; docs/agenti/traces.md).
Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/agilent-d.js, mzlab/web/shell.js, crates/mzlab-lettori/src/traces/mod.rs, crates/mzlab-lettori/src/traces/empower.rs, crates/mzlab-lettori/src/traces/chromeleon, crates/mzlab-lettori/src/bruker/lc_only.rs
import os, shutil, struct, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

ARW = '"SampleName"\t"Channel"\r"Invented"\t"UV 280"\r' + "".join(f"{k / 10}\t{(k % 7) / 100}\r" for k in range(50))
MATRIX = "Wavelength\t210\t250\t300\rTime\r" + "".join(f"{k / 10}\t0.001\t{0.002 * (k + 1)}\t0.003\r" for k in range(20))


def ch(n=40):
    """A ChemStation trace of version 179, a point each half second."""
    b = bytearray(0x1800); b[:4] = b"\x03179"
    struct.pack_into(">f", b, 0x11E, 500 * (n - 1)); struct.pack_into(">HH", b, 0x101A, 1, 2)
    b[0x104C:0x1051] = b"\x02p\0A\0"; struct.pack_into(">d", b, 0x127C, 1.0)
    return bytes(b) + b"".join(struct.pack("<d", 5 + k % 9) for k in range(n))


def unt():
    """A HyStar run with a UV trace and the pressure of the pump."""
    b = bytearray(0x45C8); b[:12] = b"#BFALCCHROM#"
    struct.pack_into("<I", b, 0x1ED0, 1); b[0x1EF0:0x1EF3] = b"254"
    t = [k / 10 for k in range(30)]
    for kind, y in ((0x40, t), (0x80, [k % 5 for k in range(30)]), (0x101, t), (0x102, [100 + k for k in range(30)])):
        b += struct.pack("<30f", *y) + struct.pack("<IIdIIdd", kind, 1, 200.0, 0, 30, 1.0, -1.0)
    return bytes(b)


def varint(v):
    out = b""
    while v > 127:
        out += bytes([v & 127 | 128]); v >>= 7
    return out + bytes([v])


def msg(*fields):
    """A message in the wire format of protocol buffers: (field, int or bytes)."""
    return b"".join(varint(f << 3) + varint(v) if isinstance(v, int) else varint(f << 3 | 2) + varint(len(v)) + v for f, v in fields)


def number(v):
    """A whole number of a section of Chromeleon: six bits in the first byte, seven in the others."""
    out, rest = [v & 63], v >> 6
    while rest:
        out[-1] |= 128; out.append(rest & 127); rest >>= 7
    return bytes(out)


def cmbx(path):
    """A sequence of two injections with a UV channel each."""
    head = lambda kind, i, parent: msg((3, msg((3, kind))), (5, bytes([i]) * 18), (6, bytes([parent]) * 18))
    items, raws = [(head(b"Sequence", 1, 0), msg((28, b"Invented")))], []
    for k in (1, 2):
        items.append((head(b"Injection", 10 + k, 1), msg((19, msg((7, msg((1, f"2024-01-02T1{k}:00:00".encode()))))), (28, f"Inj {k}".encode()))))
        axis = msg((3, b"mAU"), (4, b"Absorbance"))
        items.append((head(b"Signal", 20 + k, 10 + k), msg((5, msg((3, msg((4, 30), (6, axis))), (6, f"2024\\01\\02\\1{k}0000001.raw".encode()))), (28, b"UV_VIS_1"))))
        raw = b"".join(struct.pack("<dd", n / 10, k * (n % 6)) for n in range(30))
        body = number(1) + number(0) + number(len(raw)) + number(len(raw) + 4) + b"\x08\x01" + struct.pack(">H", len(raw) - 1) + raw + b"\0"
        raws.append((f"{k}_1{k}0000001.raw", b"PtsDDCmp" + struct.pack("<Q", 16 + len(body)) + body))
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("s.cmd", msg(*((18, a) for a, _ in items), *((19, b) for _, b in items)))
        for n, b in raws: z.writestr(n, b)
        z.writestr("header.xml", "<ChromeleonHeader/>")


d = Path(tempfile.mkdtemp(prefix="e2e_traces_"))
(d / "trace.arw").write_text(ARW, newline=""); (d / "matrix.arw").write_text(MATRIX, newline=""); (d / "cut.arw").write_text(ARW[:-2], newline="")
(d / "photo.arw").write_bytes(b"II*\0" + bytes(500)); (d / "FID1A.ch").write_bytes(ch()); (d / "lc.unt").write_bytes(unt()); cmbx(d / "backup.cmbx")
gc = d / "in" / "gc.D"; gc.mkdir(parents=True); (gc / "FID1A.ch").write_bytes(ch()); (gc / "ACQ.TXT").write_text("x")
hy = d / "in" / "hy.d"; hy.mkdir(); (hy / "hy_1.unt").write_bytes(unt())
LOOSE = {"trace.mzML": ["UV 280"], "matrix.mzML": [], "FID1A.mzML": ["FID1A"], "lc.mzML": ["UV 254 nm", "Pump pressure"], "Inj 1.mzML": ["UV_VIS_1"], "Inj 2.mzML": ["UV_VIS_1"]}

r = Run(port=free_port(), wd="/tmp/wd_traces")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def drop():
            pg.set_input_files("#pick", [str(d / n) for n in ("trace.arw", "matrix.arw", "FID1A.ch", "lc.unt", "backup.cmbx")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 6", timeout=120000)
            f = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans || 0])")
            assert sorted(f) == sorted([n, 0] for n in LOOSE), f
        step("each file is a sample without scans, a backup one for each injection", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length === 6 && E.pending.length === 0", timeout=120000)
            got = pg.evaluate("Object.fromEntries(E.files.map(f => [f.file, (f.analog || []).map(a => a.id)]))")
            assert got == LOOSE, got
            assert pg.evaluate("(window.MZLAB_LR_MISS || []).length") == 0
        step("their traces are listed with their names", opens)
        def spectra():
            k = pg.evaluate("E.files.findIndex(f => f.file === 'matrix.mzML')"); assert pg.evaluate("k => E.files[k].pda", k)
            v = pg.evaluate("k => fetch('api/uvspec?k=' + k + '&rt0=0&rt1=9').then(r => r.json())", k)
            assert v["nm"] == [210, 250, 300] and max(v["mau"]) == v["mau"][1], v
        step("the matrix of a diode array gives its UV spectra", spectra)
        def folders():
            pg.set_input_files("#pickdir", str(d / "in"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 8", timeout=60000)
            assert {"gc.mzML", "hy.mzML"} <= set(pg.evaluate("ST.files.map(f => f.name)"))
        step("folders with only the files of the detectors open", folders)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.arw"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 9", timeout=60000)
            tips = pg.evaluate("[...document.querySelectorAll('[data-partial]')].map(e => e.title)")
            assert any("1 detector of the file" in t for t in tips), tips
        step("a cut file opens and its row says so", cut)
        def photo():
            pg.set_input_files("#pick", str(d / "photo.arw"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('photo.arw')", timeout=60000)
            assert len(pg.evaluate("ST.files")) == 9
        step("a photo of the same extension is refused", photo)
        def modules():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"aperti", "agilent", "bruker"}, fams
        step("only the modules of these files were downloaded", modules)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
