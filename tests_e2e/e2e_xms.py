"""The `.xms` runs of the triple quadrupoles of Varian and Bruker (invented numbers, the writer below) open on the site: the module `bruker` alone converts them, a full scan has its trace and its
spectra, a scheduled run has a chromatogram for each transition, a run left in its `.d` folder opens too, and so does the `.sms` of an ion trap (lettori-famiglie.js; docs/agenti/varian-xms.md, varian-sms.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/formati-noti.js, mzlab/web/cartella-carica.js, crates/mzlab-lettori/src/xms
import os, shutil, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()


def run(windows, turns, peaks):
    """A file of one segment: `windows` are the (Q1 low, Q1 high, Q3 low, Q3 high) of its events, measured in turn; `peaks(event, turn)` the (m/z, intensity) of a scan."""
    n = len(windows)
    segment = bytearray(199 + 242 * n); segment[18] = n
    records, data = b"", b""
    for i in range(n):
        e = 199 + 242 * i
        struct.pack_into("<H", segment, e + 22, 14 if windows[i][2] else 18)
        struct.pack_into("<d", segment, e + 186, -20.0 if windows[i][2] else 0.0)
        struct.pack_into("<d", segment, e + 210, 1.0)
    for k in range(n * turns):
        w, p, r = windows[k % n], peaks(k % n, k // n), bytearray(282)
        struct.pack_into("<IIIId", r, 0, 17 * len(p), len(data), 0, k + 1, 1 + k * 0.05)
        struct.pack_into("<5d", r, 24, sum(y for _, y in p), w[1], w[0], w[3], w[2])
        struct.pack_into("<HH", r, 92, 1, k % n)
        struct.pack_into("<d", r, 270, max(y for _, y in p))
        records += r; data += b"".join(struct.pack("<ddB", mz, y, 0) for mz, y in p)
    head = bytearray(0xA26)
    struct.pack_into("<IIH", head, 0x20, 1577934245, 1577934845, 1); struct.pack_into("<I", head, 0x2E, n * turns)
    at = len(head)
    for i, part in enumerate((segment, records, data)):
        struct.pack_into("<Q", head, 0xA0E + 8 * i, at); at += len(part)
    first = bytearray(3238); first[:6] = b"\x1c\x00\xb0\x04\x0a\x00"
    struct.pack_into("<II", first, 38, 3238, 3238 + at); first[56:62] = b"MSData"
    return bytes(first + head + segment) + records + data


def trap(scans):
    """An `.sms` file of one segment: each scan is a list of (m/z in tenths, counts), all under 64 steps or counts, or with one more byte."""
    def number(v): return bytes([v]) if v < 64 else struct.pack(">H", 0x4000 | v)
    records, data = b"", b""
    for k, own in enumerate(scans):
        steps = [b - a for a, b in zip([0] + [m for m, _ in own], [m for m, _ in own])]
        packed = b"".join(number(s) + number(y) for s, (_, y) in zip(steps, own)) + b"\0\0"
        records += struct.pack("<IIIdHIHHHIHB", len(packed), len(data), k + 1, 1 + k * 0.05, 9000, sum(y for _, y in own), 350, 40, 0, max(y for _, y in own), 1, 0); data += packed
    head = bytearray(66 + 55)
    struct.pack_into("<II", head, 0x10, 1577934245, 1577934845); struct.pack_into("<H", head, 0x18, 1); struct.pack_into("<I", head, 0x1E, len(scans))
    for at, v in ((0x2A, 66), (0x32, len(head)), (0x3A, len(head) + len(records))): struct.pack_into("<I", head, at, v)
    struct.pack_into("<Hdd", head, 66, 1, 0.0, 9.0)
    body = bytes(head) + records + data
    first = bytearray(3238); first[:4] = b"\x1c\x00\x09\x03"
    struct.pack_into("<II", first, 38, 3238, 3238 + len(body)); first[56:62] = b"MSData"
    return bytes(first) + body


FULL = run([(50, 300, 0, 0)], 6, lambda _, t: [(91.1, 100 + t), (180.2, 50), (250.3, 10)])
MRM = run([(299.65, 300.35, 149.85, 150.55), (221.65, 222.35, 110.65, 111.35)], 5, lambda e, t: [(150.2 if e == 0 else 111.0, 10 * (t + 1) * (e + 1))])
d = Path(tempfile.mkdtemp(prefix="e2e_xms_"))
(d / "full.xms").write_bytes(FULL); (d / "mrm.xms").write_bytes(MRM); (d / "cut.xms").write_bytes(MRM[:3000])
(d / "trap.SMS").write_bytes(trap([[(911, 200 + t), (1802, 40), (2503, 7)] for t in range(6)]))
folder = d / "in" / "gc1.d"; folder.mkdir(parents=True)
(folder / "gc1.d.xms").write_bytes(FULL); (folder / "SampleInfo.xml").write_text("<x/>")

r = Run(port=free_port(), wd="/tmp/wd_xms")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def drop():
            pg.set_input_files("#pick", [str(d / "full.xms"), str(d / "mrm.xms")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2", timeout=120000)
            f = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans || 0]).sort()"); assert f == [["full.mzML", 6], ["mrm.mzML", 0]], f
        step("a full scan and a run of transitions are two samples", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            k = pg.evaluate("E.files.findIndex(f => f.file === 'full.mzML')")
            tic = pg.evaluate("(async k => (await (await fetch('api/chrom?k=' + k + '&level=1')).json()))", k)
            assert tic["y"] == [160 + t for t in range(6)], tic
            s = pg.evaluate("(async k => (await (await fetch('api/scan?k=' + k + '&sid=0')).json()))", k)
            assert [y for y in s.get("py", s.get("y", [])) if y] == [100, 50, 10], s
        step("the full scan has its trace and its spectra", opens)
        def transitions():
            got = pg.evaluate("E.files.filter(f => f.file === 'mrm.mzML').map(f => [f.kind, f.srm, f.chromatograms])"); assert got == [["mrm", 2, 3]], got
        step("the run of transitions is open", transitions)
        def in_folder():
            pg.set_input_files("#pickdir", str(d / "in"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 3", timeout=60000)
            assert "gc1.d.mzML" in pg.evaluate("ST.files.map(f => f.name)")
        step("a run in its `.d` folder opens", in_folder)
        def ion_trap():
            pg.set_input_files("#pick", str(d / "trap.SMS"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 4", timeout=60000)
            pg.wait_for_function("E.files.some(f => f.file === 'trap.mzML') && E.pending.length === 0", timeout=60000)
            got = pg.evaluate("""(async () => { const k = E.files.findIndex(f => f.file === 'trap.mzML'), s = await (await fetch('api/scan?k=' + k + '&sid=2')).json();
              return [(await (await fetch('api/chrom?k=' + k + '&level=1')).json()).y, (s.py || s.y).filter(y => y)] })()""")
            assert got == [[247 + t for t in range(6)], [202, 40, 7]], got
        step("the run of an ion trap opens with its trace and its spectra", ion_trap)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.xms"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('This .xms or .sms file cannot be read')", timeout=60000)
        step("a cut file is told", cut)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"bruker"}, fams
        step("only the module bruker was downloaded", module)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
