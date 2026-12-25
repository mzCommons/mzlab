"""An Agilent ion-mobility `.d` (invented numbers, `agilent_sintetico.write_ims`) picked as a folder opens on the site: every frame is one spectrum and its trace is their ion
current (agilent-d.js, module `agilent`; docs/agenti/agilent-ims.md). Needs the site and the modules: tools/prepara_sito.py."""
# covers: mzlab/web/agilent-d.js, crates/mzlab-core/src/agilent/ims
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools"))
import agilent_sintetico
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))


d = Path(tempfile.mkdtemp(prefix="e2e_ims_"))
run = agilent_sintetico.write_ims(d, "ims.d", 3)
r = Run(port=free_port(), wd="/tmp/wd_agilent_ims")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def folder():
            pg.set_input_files("#pickdir", str(run))
            pg.wait_for_function("UPBUSY === 0 && ST.files.length === 1", timeout=120000)
            f = pg.evaluate("ST.files[0]"); assert (f.get("n_spectra") or f["scans"]) == 3, f
        step("the folder is one sample of three frames", folder)
        def opens():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            tic = pg.evaluate("(async () => (await (await fetch('api/chrom?k=0&level=1')).json()))()")
            assert tic["y"] == [400, 400, 400] and [round(x, 3) for x in tic["rt"]] == [0.5, 1, 1.5], tic
        step("its trace is the ion current of the frames", opens)
        def mobility():
            m = pg.evaluate("(async () => { const r = await fetch('api/mobility?k=0&level=1'); return [r.status, await r.json()]; })()")
            assert m[0] == 200 and m[1]["unit"] == "ms", m
        step("its ion mobility is read from the folder in place, in ms", mobility)
        def missed(): assert pg.evaluate("(window.MZLAB_LR_MISS||[]).length") == 0
        step("no route missed", missed)
finally:
    r.close(); r.report(); shutil.rmtree(d, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
