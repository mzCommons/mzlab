"""A Bruker flex (MALDI) sample, a folder of spots with `fid` and `acqus` (invented numbers, written here), opens on the site as one native sample: picked as a folder, and inside a .zip.
Only the module `brukerflex` is downloaded and the spectra are read through it (agilent-d.js `BrukerFlex`, zip-open.js, lettore-esterno.js; docs/agenti/bruker-flex.md).
Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/agilent-d.js, mzlab/web/zip-open, mzlab/web/lettore-esterno.js, crates/mzlab-lettori/src/brukerflex
import os, shutil, struct, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))


def spectrum(folder, second, peak):
    """An MS spectrum of 1500 samples: t = 20 000 + 2 i ns, sqrt(m/z) = (t - 100) / 500, one peak at the sample `peak`."""
    counts = [0] * 1500; counts[peak - 1:peak + 2] = [200, 900, 210]
    folder.mkdir(parents=True)
    (folder / "fid").write_bytes(struct.pack("<1500i", *counts))
    keys = {"AQ_DATE": f"<2031-02-03T04:05:{second:02}.500+01:00>", "AQOP_m": 1, "BYTORDA": 0, "DELAY": 20000, "DW": 2, "ML1": 4000000, "ML2": 100, "ML3": 0, "POLARI": 1, "SPType": 0, "TD": 1500}
    (folder / "acqus").write_text("##TITLE=  invented\n##SPECTROMETER/DATASYSTEM=  Bruker Flex Series\n" + "".join(f"##${k}= {v} \n" for k, v in keys.items()) + "##END= \n")


d = Path(tempfile.mkdtemp(prefix="e2e_flex_"))
for i, spot in enumerate(("0_B1", "0_B2", "0_B3")): spectrum(d / "plate" / spot / "1" / "1SRef", 10 * i, 50 + 100 * i)
(d / "plate" / "0_B1" / "1" / "1SRef" / "pdata").mkdir(); (d / "plate" / "0_B1" / "1" / "1SRef" / "pdata" / "procs").write_text("the maker's results")
shutil.copytree(d / "plate", d / "zipped" / "second")
archive = d / "campaign.zip"
with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted((d / "zipped").rglob("*")):
        if f.is_file(): z.write(f, "data/" + f.relative_to(d / "zipped").as_posix())

r = Run(port=free_port(), wd="/tmp/wd_bruker_flex")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        def scans(name):
            pg.wait_for_function("n => UPBUSY === 0 && ST.files.some(f => f.name === n)", arg=name, timeout=120000)
            return pg.evaluate("n => { const f = ST.files.find(x => x.name === n); return f.n_spectra || f.scans; }", name)
        def folder():
            pg.set_input_files("#pickdir", str(d / "plate"))
            assert scans("plate.mzML") == 3, pg.evaluate("ST.files")
            assert pg.evaluate("ST.files.map(f => f.name)") == ["plate.mzML"]
            assert pg.evaluate("(async () => (await window.MZLAB_RUST_READY).isNative('plate.mzML'))()")
        step("the folder of spots is one native sample of three spectra", folder)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            tic = pg.evaluate("(async () => (await (await fetch('api/chrom?k=0&level=1')).json()))()")
            assert tic["y"] == [1310, 1310, 1310] and [round(x, 3) for x in tic["rt"]] == [0, 0.167, 0.333], tic
        step("its trace is the sum of each spectrum in the order of time", opens)
        def zipped():
            pg.set_input_files("#pick", str(archive))
            assert scans("second.mzML") == 3, pg.evaluate("ST.files")
            assert "fid" not in pg.evaluate("(document.querySelector('#up') || {}).innerText || ''")
        step("the same sample inside a .zip opens too", zipped)
        def module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0].split(".")[0] for u in asked}
            fams.discard("manifest"); assert fams == {"brukerflex"}, fams
            assert pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0
        step("only the module brukerflex was downloaded and no route missed", module)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
