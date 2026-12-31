"""The small exchange formats (invented numbers): a GAML and an AnIML run, a `.mea` and a `.raw` of TotalChrom open on the site through the modules `misc` and `traces` alone, a `.mea.gz` as its `.mea`, and a GAML of another technique is refused by name, as a `.HITS` of an atom probe is
(lettori-famiglie.js; docs/agenti/small-formats.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/lettore-esterno.js, mzlab/web/shell.js, mzlab/web/formati-noti.js, mzlab/web/gz-flusso.js, mzlab/web/cartella-carica.js, crates/mzlab-lettori/src/markup, crates/mzlab-lettori/src/totalchrom.rs, mzlab/web/upload-helpers.js, crates/mzlab-lettori/src/mea.rs
import base64, gzip, os, shutil, sqlite3, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()


def b64(v):
    return base64.b64encode(struct.pack(f"<{len(v)}d", *v)).decode()


def values(v):
    return f'<values byteorder="INTEL" format="FLOAT64" numvalues="{len(v)}">{b64(v)}</values>'


SPECTRA = [([100.25, 150.5], [10, 40]), ([100.25, 180.5, 210.5], [5, 60, 7])]
GAML = ('<GAML version="1.20"><experiment name="Mix 1"><trace name="+ c ESI Full ms" technique="MS"><coordinates units="MINUTES">' + values([0.5, 1.0]) + "</coordinates>"
        + "".join(f'<Xdata units="MASSCHARGERATIO">{values(x)}<Ydata units="UNKNOWN">{values(y)}</Ydata></Xdata>' for x, y in SPECTRA) + "</trace></experiment></GAML>")
NMR = f'<GAML version="1.20"><experiment name="x"><trace technique="NMR"><Xdata label="Shift" units="PPM">{values([1, 2])}<Ydata units="UNKNOWN">{values([1, 2])}</Ydata></Xdata></trace></experiment></GAML>'


def series(sid, dep, unit, v):
    return f'<Series name="{sid}" seriesID="{sid}" dependency="{dep}" seriesType="Float64"><EncodedValueSet>{b64(v)}</EncodedValueSet><Unit label="{unit}"/></Series>'


ANIML = ('<AnIML version="0.90"><ExperimentStepSet><ExperimentStep name="MS" experimentStepID="M"><Result name="MS"><SeriesSet name="Spectrum" length="2">'
         + series("X", "independent", "m/z", SPECTRA[0][0]) + series("Y", "dependent", "counts", SPECTRA[0][1]) + "</SeriesSet></Result></ExperimentStep></ExperimentStepSet></AnIML>")
ROWS = [[0, 100, 5], [0, 60, 50], [0, 100, 5]]
MEA = (b"Chunk averages = 5\nChunk sample count = 3\nChunk trigger repetition = 500 [ms]\nChunks count = 3\n\0" + b"".join(struct.pack("<3h", *r) for r in ROWS))
FID = [1000, 5000, 9000, 1010]


def text(t):
    return struct.pack(">I", len(t)) + t + bytes(-len(t) % 4)


def user():
    return text(b"lab") + text(b"station 1") + bytes([0, 0, 0, 0, 1, 0, 7, 228, 1, 5, 4, 3])


# the head of a `.raw` of TotalChrom (docs/agenti/small-formats.md), then the points, 25 for each second
N = struct.pack(">I", len(FID))
PENX = (b"PENX" + bytes(24) + text(b"a") + text(b"b") + user() * 2 + bytes(28 + 12 + 4) + text(b"lab") + text(b"day.seq") + bytes(4) + text(b"BUILT-IN") + bytes(12)
        + struct.pack(">d", len(FID) / 1500) + bytes(4) + text(b"None") + bytes(4) + struct.pack(">d", 1) + bytes(4) + N + bytes(8) + text(b"A") + bytes(20)
        + text(b"007") + text(b"gc.raw") + text(b"gc") + bytes(8) + text(b"oven") * 6 + bytes(80) + N + struct.pack(f">{len(FID)}i", *FID))
d = Path(tempfile.mkdtemp(prefix="e2e_exchange_"))
for name, body in (("run.gaml", GAML.encode()), ("one.animl", ANIML.encode()), ("ims.mea", MEA), ("packed.mea.gz", gzip.compress(MEA)), ("cut.mea.gz", gzip.compress(MEA)[:5]), ("R1.HITS", bytes(range(64))), ("gc.raw", PENX), ("nmr.gaml", NMR.encode())):
    (d / name).write_bytes(body)

def mzdb(path):
    """Two spectra of two points each; the block with the last point is missing, so the second spectrum is short."""
    db = sqlite3.connect(path)
    db.executescript("create table data_encoding(id integer primary key,mode text,mz_precision integer,intensity_precision integer);"
                     "insert into data_encoding values(1,'centroid',64,32);"
                     "create table spectrum(id integer primary key,time real,ms_level integer,tic real,data_encoding_id integer,data_points_count integer);"
                     "insert into spectrum values(1,60,1,30,1,2),(2,120,1,70,1,2);"
                     "create table bounding_box(id integer primary key,data blob);")
    for i in (1, 2, 3):
        db.execute("insert into bounding_box values(?,?)", (i, struct.pack("<IIdf", (i + 1) // 2, 1, 100 + 10 * i, 10 * i)))
    db.commit()
    db.close()


mzdb(d / "short.mzdb")

r = Run(port=free_port(), wd="/tmp/wd_exchange")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def drop():
            pg.set_input_files("#pick", [str(d / n) for n in ("run.gaml", "one.animl", "ims.mea")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 3", timeout=120000)
            f = pg.evaluate("ST.files.map(f => f.n_spectra || f.scans || 0).sort()"); assert f == [0, 1, 2], f
        step("a GAML, an AnIML and a .mea are three samples", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
            def scan(name, sid):
                k = pg.evaluate("n => E.files.findIndex(f => f.file.startsWith(n))", name); assert k >= 0, name
                s = pg.evaluate("(async ([k, i]) => (await (await fetch('api/scan?k=' + k + '&sid=' + i)).json()))", [k, sid])
                return [y for y in s.get("py", s.get("y", [])) if y]
            assert scan("run", 1) == [5, 60, 7], scan("run", 1)
            assert scan("one", 0) == [10, 40], scan("one", 0)
        step("their spectra are read", opens)
        def totalchrom():
            pg.set_input_files("#pick", str(d / "gc.raw"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 4", timeout=60000)
            assert pg.evaluate("ST.files.map(f => f.name)")[-1] == "gc.mzML", pg.evaluate("ST.files.map(f => f.name)")
            pg.click("#opbtn"); pg.wait_for_function("E.files.some(f => f.file.startsWith('gc')) && E.pending.length === 0", timeout=60000)
            k = pg.evaluate("E.files.findIndex(f => f.file.startsWith('gc'))")
            t = pg.evaluate("(async k => (await (await fetch(`api/analog?k=${k}&i=${E.files[k].analog[0].i}&n=300`)).json()))", k)
            assert t.get("y") == FID, t
        step("a .raw of TotalChrom is told from a Thermo .raw by its first bytes and opens as the trace of its detector", totalchrom)
        def packed():
            pg.set_input_files("#pick", str(d / "packed.mea.gz"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 5", timeout=60000)
            pg.click("#opbtn"); pg.wait_for_function("E.files.some(f => f.file.startsWith('packed')) && E.pending.length === 0", timeout=60000)
            def traces(name):
                return pg.evaluate("""(async n => { const k = E.files.findIndex(f => f.file.startsWith(n)), out = [];
                  for (const a of E.files[k].analog) { const t = await (await fetch(`api/analog?k=${k}&i=${a.i}&n=300`)).json(); out.push([a.name || "", t.x, t.y]); } return out; })""", name)
            assert traces("packed") and traces("packed") == traces("ims"), (traces("packed"), traces("ims"))
        step("a .mea.gz opens with the traces of its .mea", packed)
        def refused():
            pg.set_input_files("#pick", [str(d / "R1.HITS"), str(d / "cut.mea.gz")])
            pg.wait_for_function("UPBUSY === 0 && document.querySelector('#unopen').innerText.includes('R1.HITS')", timeout=60000)
            t = pg.inner_text("#unopen"); assert ".RHIT, .epos or .pos" in t and "err.file" not in t, t
            pg.wait_for_function("/cut\\s+The file is damaged/.test(document.querySelector('#flst').innerText)", timeout=60000)
            assert pg.evaluate("ST.files.length") == 5, pg.evaluate("ST.files.map(f => f.name)")
        step("a .HITS is refused with the files to open in its place, a .mea.gz cut in its head as damaged", refused)
        def nmr():
            pg.set_input_files("#pick", str(d / "nmr.gaml"))
            pg.wait_for_function("UPBUSY === 0 && document.body.innerText.includes('NMR')", timeout=60000)
        step("a GAML with an NMR spectrum is refused with its technique", nmr)
        def short():
            pg.set_input_files("#pick", str(d / "short.mzdb"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 6", timeout=60000)
            said = "() => [...document.querySelectorAll('[title]')].map(e => e.title).join(' ') + document.body.innerText"
            pg.wait_for_function("document.body.innerHTML.includes('declares')", timeout=30000)
            t = pg.evaluate(said); assert "declares 2 scans, 1 found" in t and "declares 3 scans" not in t, t
        step("a spectrum short of points is counted once: two declared, one whole", short)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"misc", "traces"}, fams
        step("only the modules misc and traces (TotalChrom) were downloaded", module)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
