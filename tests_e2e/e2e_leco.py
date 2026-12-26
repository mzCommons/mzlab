"""A LECO run, one `.peg` file (invented numbers, the writer below), and the same run inside a `.smp` open on the site as native samples: the module `misc` alone reads them, the trace is the sum of the
masses, a cut copy opens with the masses it has and says it is cut, and one without spectra is told (lettori-famiglie.js; docs/agenti/leco.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/formati-noti.js, crates/mzlab-lettori/src/leco
import os, shutil, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()

MASSES, SPECTRA = 5, 30


def value(m, k):
    return 0 if m == 3 else (m + 1) * 10 + k


def peg():
    """Masses 50 to 54, 30 spectra at 10 a second from 60 s."""
    head = b"\0" * 28 + struct.pack("<Id32x2d6xH6x", SPECTRA, 60.0, 1.8, 17.0, 1) + b"CItrSegment" + struct.pack("<HddHHdd", 0x66, 0, SPECTRA / 10, 50, MASSES, 10, 1500)
    rows = b"".join(struct.pack("<H", value(m, k)) for m in range(MASSES) for k in range(SPECTRA))
    body = head + b"\0" * 4 + rows + b"\1" * (4 * SPECTRA)
    whole = len(body) + 40
    return b"Hs&S" + struct.pack("<6I", 1, 28, len(head), len(body), len(body) + 32, whole) + body[28:] + b"\0" * 32 + struct.pack("<d", 41000.25)


PEG = peg()
d = Path(tempfile.mkdtemp(prefix="e2e_leco_"))
(d / "a.peg").write_bytes(PEG)
(d / "b.smp").write_bytes(b"\xce\xc0\xc0\x1e\2\0" + struct.pack("<I", 20) + b"\0" * 10 + b".Peg" + PEG)
start = struct.unpack_from("<I", PEG, 12)[0] + 4
(d / "cut.peg").write_bytes(PEG[:start + 2 * 2 * SPECTRA + 7]); (d / "head.peg").write_bytes(PEG[:start - 20])

r = Run(port=free_port(), wd="/tmp/wd_leco")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []; pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori" in q.url and q.url.endswith(".wasm") else None)
        def opens():
            pg.set_input_files("#pick", [str(d / "a.peg"), str(d / "b.smp")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2", timeout=120000)
            assert asked and all("/misc/" in u for u in asked), asked
            got = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans]).sort()"); assert got == [["a.mzML", SPECTRA], ["b.mzML", SPECTRA]], got
            assert pg.evaluate("(async () => (await window.MZLAB_RUST_READY).isNative(ST.files[0].name))()")
        step("a .peg and a .smp are native samples", opens)
        def points():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            for k in (0, 1):
                s = pg.evaluate("(async k => (await (await fetch('api/scan?k=' + k + '&sid=7')).json()))", k)
                assert [y for y in s.get("py", s.get("y", [])) if y] == [17, 27, 37, 57], s
                tic = pg.evaluate("(async k => (await (await fetch('api/chrom?k=' + k + '&level=1')).json()))", k)
                assert tic["y"] == [sum(value(m, i) for m in range(MASSES)) for i in range(SPECTRA)], tic
        step("the spectra and the trace are those of the matrix", points)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.peg"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 3", timeout=60000)
            chip = pg.locator("abbr[data-partial]"); chip.first.wait_for(timeout=20000)
            assert chip.count() == 1 and "the file ends early" in chip.get_attribute("title"), chip.all_inner_texts()
        step("a cut run opens with the masses it has, and it is said", cut)
        def told():
            pg.set_input_files("#pick", str(d / "head.peg"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('This LECO file cannot be read')", timeout=60000)
        step("a file without spectra is told", told)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
