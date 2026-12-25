"""A Bruker ion-trap run, a `.d` folder with `Analysis.yep` (invented numbers, written here), opens on the site as one native sample when its folder is picked,
and so does its data file alone under the name of the sample (`S1.yep`).
Only the module `bruker` is downloaded and the spectra are read through it (agilent-d.js `BrukerD`, lettore-esterno.js; docs/agenti/bruker-yep.md).
Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/agilent-d.js, mzlab/web/lettore-esterno.js, crates/mzlab-lettori/src/brukeryep
import os, shutil, struct, sys, tempfile, zlib; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))


def block(kind, spectrum, part, data):
    z = zlib.compress(data)
    return b"\xfa\x0b\xdb\xdb" + struct.pack("<11I", len(z), 0, kind, 1, 0, 0, 0, 0, spectrum, part, 0) + z


def profile(seconds, height):
    """A spectrum from m/z 100 to 300 in steps of 0.1: 20, `height`, 30 around m/z 200, the rest empty."""
    words = [-1999, 20, height, 30, -3001]
    precursors = struct.pack("<HHIII", 16, 10, 0, 1, 0)      # no precursor: an MS spectrum
    head = [0] * 24
    head[0], head[12], head[18], head[20], head[21], head[23] = 96 + len(precursors) + 4 * len(words), len(precursors), 10, 1000, 3000, seconds * 15625
    return struct.pack("<24i", *head) + precursors + struct.pack(f"<{len(words)}i", *words)


d = Path(tempfile.mkdtemp(prefix="e2e_yep_"))
run = d / "trap.d"; run.mkdir()
(run / "Analysis.yep").write_bytes(b"Yellop1.1\0".ljust(64, b"\0") + b"".join(block(0x13B, k + 1, 2010, profile(30 * (k + 1), h)) for k, h in enumerate((500, 900, 700))) + block(0x13D, 0, 0, bytes(40)))
(run / "desktop.ini").write_text("[.ShellClassInfo]")

r = Run(port=free_port(), wd="/tmp/wd_bruker_yep")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def folder():
            pg.set_input_files("#pickdir", str(run))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 1", timeout=120000)
            f = pg.evaluate("ST.files[0]"); assert f["name"] == "trap.mzML" and (f.get("n_spectra") or f["scans"]) == 3, f
            assert pg.evaluate("(async () => (await window.MZLAB_RUST_READY).isNative('trap.mzML'))()")
        step("the folder is one native sample of three spectra", folder)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            tic = pg.evaluate("(async () => (await (await fetch('api/chrom?k=0&level=1')).json()))()")
            assert tic["y"] == [550, 950, 750] and [round(x, 3) for x in tic["rt"]] == [0.5, 1, 1.5], tic
        step("its trace is the sum of each spectrum", opens)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"bruker"}, fams
            assert pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0
        step("only the module bruker was downloaded and no route missed", module)
        def alone():
            shutil.copy(run / "Analysis.yep", d / "S1.yep"); (d / "S2.yep").write_bytes(b"other bytes")
            pg.set_input_files("#pick", [str(d / "S1.yep"), str(d / "S2.yep")])
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 2", timeout=120000)
            f = pg.evaluate("ST.files.find(x => x.name === 'S1.mzML')"); assert f and (f.get("n_spectra") or f["scans"]) == 3, f
            assert "Bruker .yep file" in pg.evaluate("document.body.innerText"), "the other file is refused"
        step("the data file alone is the run with its name; the same extension with other bytes is refused", alone)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
