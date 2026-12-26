"""The files of the IONTOF mass spectrometers (invented numbers, the writer below) open on the site: the module `misc` alone converts them, each scan over the surface is a spectrum with its time,
and a cut file is told (lettori-famiglie.js; docs/agenti/iontof.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/formati-noti.js, mzlab/web/cartella-carica.js, crates/mzlab-lettori/src/iontof
import os, shutil, struct, sys, tempfile, zlib; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()


def block(kind, name, n, value):
    return struct.pack("<B6I", kind, 25, len(name), 0, n, len(value), len(value)) + name.encode() + value


def tree(at, name, item):
    """The bytes of `item` placed at `at`: a folder is a list of (name, item), a packed value a tuple of one."""
    if isinstance(item, bytes): return block(0, name, 0, item)
    if isinstance(item, tuple): return block(0x80, name, 0, zlib.compress(item[0]))
    rows, names, body = b"", b"", b""; text = 41 + 33 * len(item); size = text + sum(len(n) for n, _ in item)
    for n, child in item:
        rows += struct.pack("<B4I2Q", 0, text + len(names), len(n), 0, 1, 0, at + 25 + len(name) + size + len(body)); names += n.encode()
        body += tree(at + 25 + len(name) + size + len(body), n, child)
    return block(1, name, len(item), bytes(41) + rows + names) + body


SF, K0 = 50000.0, -1000.0
raw = []
for k, ions in enumerate([[90000, 90000, 200000], [90000], [90000, 250000]]):
    raw += [("   6", struct.pack("<I", k)), ("  18", struct.pack("<Q", 10**9 * (k + 1))), ("  14", (struct.pack(f"<{len(ions) + 2}I", 0xC0000001, 0xD0000000, *ions),))]
scale = [("sf", struct.pack("<d", SF)), ("k0", struct.pack("<d", K0)), ("channelwidth", struct.pack("<d", 50.0))]
RUN = b"ITStrF01" + tree(8, "", [("MassScale", scale), ("rawdata", raw)])
d = Path(tempfile.mkdtemp(prefix="e2e_iontof_"))
(d / "sims.itm").write_bytes(RUN); (d / "cut.itm").write_bytes(RUN[:60])

r = Run(port=free_port(), wd="/tmp/wd_iontof")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []; pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori" in q.url and q.url.endswith(".wasm") else None)
        def drop():
            pg.set_input_files("#pick", str(d / "sims.itm"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 1", timeout=120000)
            f = pg.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans])"); assert f == [["sims.mzML", 3]], f
            assert asked and all("/misc/" in u or "/misc." in u for u in asked), asked
        step("a raw run is a sample of three scans", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            tic = pg.evaluate("(async () => (await (await fetch('api/chrom?k=0&level=1')).json()))()"); assert tic["y"] == [3, 1, 2], tic
            s = pg.evaluate("(async () => (await (await fetch('api/scan?k=0&sid=0')).json()))()")
            assert [y for y in s.get("py", s.get("y", [])) if y] == [2, 1], s
        step("the scans have their total and their ions", opens)
        def cut():
            pg.set_input_files("#pick", str(d / "cut.itm"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('This IONTOF file cannot be read')", timeout=60000)
        step("a cut file is told", cut)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
