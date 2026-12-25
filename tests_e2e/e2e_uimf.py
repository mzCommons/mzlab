"""An ion-mobility run of PNNL, one `.uimf` file (a SQLite database with invented numbers, written here by Python's own SQLite), is dropped on the site: the module `bruker` alone is
downloaded, converts it, and the trace has one point for each MS frame (lettori-famiglie.js; docs/agenti/uimf.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/lettori-famiglie.js, mzlab/web/formati-noti.js, crates/mzlab-lettori/src/uimf
import os, shutil, sqlite3, struct, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))


def scan(bins):
    """The counts of a scan as the file keeps them: skips and counts in 32 bits, LZF with literals alone."""
    words, at = [], 0
    for b, y in bins:
        words += [at - b, y] if b > at else [y]; at = b + 1
    raw = struct.pack(f"<{len(words)}i", *words)
    return b"".join(bytes([len(p) - 1]) + p for p in (raw[i:i + 32] for i in range(0, len(raw), 32)))


def write(path):
    """Three MS frames of two scans, ions at m/z 100 and 400: `m/z = (0.5 (bin / 1000 - 0.1))^2`."""
    c = sqlite3.connect(path)
    c.execute("CREATE TABLE Global_Params (ParamID INTEGER NOT NULL, ParamName TEXT NOT NULL, ParamValue TEXT)")
    c.executemany("INSERT INTO Global_Params VALUES (?,?,?)", [(1, "BinWidth", "1"), (2, "InstrumentName", "IMS invented"), (3, "TOFIntensityType", "ADC")])
    names = ("StartTime", "FrameType", "AverageTOFLength", "CalibrationSlope", "CalibrationIntercept")
    c.execute("CREATE TABLE Frame_Param_Keys (ParamID INTEGER NOT NULL, ParamName TEXT NOT NULL)")
    c.executemany("INSERT INTO Frame_Param_Keys VALUES (?,?)", list(enumerate(names)))
    c.execute("CREATE TABLE Frame_Params (FrameNum INTEGER NOT NULL, ParamID INTEGER NOT NULL, ParamValue TEXT)")
    c.execute("CREATE TABLE Frame_Scans (FrameNum INTEGER NOT NULL, ScanNum INTEGER NOT NULL, NonZeroCount INTEGER NOT NULL, BPI INTEGER NOT NULL, BPI_MZ DOUBLE NOT NULL, TIC INTEGER NOT NULL, Intensities BLOB)")
    for f, h in enumerate((500, 900, 700), 1):
        c.executemany("INSERT INTO Frame_Params VALUES (?,?,?)", [(f, k, str(v)) for k, v in enumerate((f / 2, 1, 100000, 0.5, 0.1))])
        for s, bins in ((10, [(20100, h)]), (15, [(20100, 20), (40100, 30)])):
            y = [b[1] for b in bins]
            c.execute("INSERT INTO Frame_Scans VALUES (?,?,?,?,?,?,?)", (f, s, len(y), max(y), 100.0, sum(y), scan(bins)))
    c.commit(); c.close()


d = Path(tempfile.mkdtemp(prefix="e2e_uimf_"))
write(d / "ims.UIMF")

r = Run(port=free_port(), wd="/tmp/wd_uimf")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def drop():
            pg.set_input_files("#pick", str(d / "ims.UIMF"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 1", timeout=120000)
            f = pg.evaluate("ST.files[0]"); assert f["name"] == "ims.mzML" and (f.get("n_spectra") or f["scans"]) == 3, f
        step("the file is one sample of three spectra", drop)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            tic = pg.evaluate("(async () => (await (await fetch('api/chrom?k=0&level=1')).json()))()")
            assert tic["y"] == [550, 950, 750] and [round(x, 3) for x in tic["rt"]] == [0.5, 1, 1.5], tic
        step("its trace adds the scans of each frame", opens)
        def mobility():
            m = pg.evaluate("(async () => { const r = await fetch('api/mobility?k=0&level=1'); return [r.status, await r.json()]; })()")
            assert m[0] == 200 and m[1]["unit"] == "ms", m
        step("its ion mobility is read from the file in place, in ms", mobility)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"bruker"}, fams
            assert pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0
        step("only the module bruker was downloaded and no route missed", module)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
