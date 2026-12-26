# e2e_zip: a .zip dropped on the site opens like the files inside it (zip-open.js, zip-worker.js, the lazy .wasm `zip`, mzlab_core::zipread; docs/agenti/zip-open.md).
# A zip with an mzML, a .d folder and a text file gives the mzML row (the .d files reach the page, the text file does not); a zip with a complete .D run gives one row for the run; a zip of text files only gives the notice
# «holds no mass-spectrometry file»; afterwards no conv/gz~*.zip is left in the browser storage. Synthetic files only (mzml_grande.py).
# Needs the built site: python3 tools/prepara_sito.py
# covers: mzlab/web/zip-open, mzlab/web/zip-worker, mzlab/web/shell.js, crates/mzlab-pack-wasm, crates/mzlab-core/src/zipread
import os, shutil, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mzml_grande   # before lib: lib puts tools/ first on the path, where a script of the same name lives
from lib import *
import agilent_sintetico
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))

TEMPS = """async () => { try { const c = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab")).getDirectoryHandle("conv");
  const out = []; for await (const [n] of c.entries()) if (/^gz~.*\\.zip$/.test(n)) out.push(n); return out; } catch (_) { return []; } }"""

d = Path(tempfile.mkdtemp(prefix="e2e_zip_"))
mz = d / "s.mzML"; mzml_grande.write(str(mz), n_ms1=60, n_ms2=0, peaks=40, seed=7, minutes=2.0)
mixed, text, runs = d / "campaign.zip", d / "notes.zip", d / "runs.zip"
agilent_sintetico.write(d / "agilent", "run7.D")
with zipfile.ZipFile(runs, "w", zipfile.ZIP_DEFLATED) as z:
    for q in sorted((d / "agilent").rglob("*")):
        if q.is_file(): z.write(q, q.relative_to(d / "agilent"))
with zipfile.ZipFile(mixed, "w", zipfile.ZIP_DEFLATED) as z:
    z.write(mz, "run/s.mzML")
    z.writestr("run/S1.d/AcqData/MSScan.bin", os.urandom(4096))
    z.writestr("run/S1.d/AcqData/MSScan.xsd", "<xs:schema/>")
    z.writestr("run/readme.txt", "plain notes")
    z.writestr("__MACOSX/run/._s.mzML", b"fork")
with zipfile.ZipFile(text, "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("a.txt", "one"); z.writestr("b.csv", "x,y\n1,2\n")

r = Run(port=free_port(), wd="/tmp/wd_e2e_zip")
try:
    with sync_playwright() as p:
        pg = r.page(p)

        def mixed_zip():
            pg.set_input_files("#pick", str(mixed))
            pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name === 's.mzML')", timeout=240000)
            names = pg.evaluate("ST.files.map(f => f.name)")
            assert "s.mzML" in names and not any(n.endswith((".txt", ".zip")) or n.startswith("._") for n in names), names
            # the zip keeps every file of the .d folder: its scan list arrived, so the notice names the folder and the one file it lacks; readme.txt never leaves the zip
            body = pg.evaluate("document.body.innerText")
            assert pg.evaluate("I18N.t('err.file.agilentNoPeaks', { name: 'S1.d' })") in body and "readme.txt" not in body, "the .d files of the zip did not reach the page, or the text file did"
            open_first(pg, timeout=240000); ready(pg, timeout=240000)
        step("a zip with an mzML, a .d folder and a text file gives the mzML row; the text file and __MACOSX are left out", mixed_zip)

        def run_zip():
            pg.click("#unopen [data-a=close]")       # the notice of the incomplete run above
            pg.set_input_files("#pick", str(runs))
            pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name === 'run7.mzML')", timeout=240000)
            assert "MSPeak.bin" not in pg.evaluate("(document.getElementById('unopen') || {}).textContent || ''"), "the members of the run were read as loose files"
        step("a zip of an Agilent .D run gives the run as one row, as the dropped folder does", run_zip)

        def in_folder():
            box = d / "download"; box.mkdir(); shutil.copy(mz, d / "inside.mzML")
            with zipfile.ZipFile(box / "data.zip", "w", zipfile.ZIP_DEFLATED) as z: z.write(d / "inside.mzML", "inside.mzML")
            (box / "photo.png").write_bytes(b"x")
            pg.set_input_files("#pickdir", str(box))
            pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name === 'inside.mzML')", timeout=240000)
        step("a zip in a chosen folder opens like the zip alone", in_folder)

        def under_a_run():
            shutil.copy(mz, d / "hidden.mzML")
            with zipfile.ZipFile(d / "run9.raw", "w", zipfile.ZIP_DEFLATED) as z: z.write(d / "hidden.mzML", "hidden.mzML")
            pg.set_input_files("#pick", str(d / "run9.raw"))
            pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name === 'hidden.mzML')", timeout=240000)
            assert not pg.evaluate("ST.files.some(f => f.name.startsWith('run9'))"), "the archive has a row of its own"
        step("a zip under the name of a run (.raw) opens like the zip", under_a_run)

        def text_zip():
            n = pg.evaluate("ST.files.length")
            pg.set_input_files("#pick", str(text))
            pg.wait_for_function("UPBUSY === 0 && /holds no mass-spectrometry file/.test(document.body.innerText)", timeout=120000)
            assert pg.evaluate("ST.files.length") == n, "a text-only zip added a row"
            body = pg.evaluate("document.body.innerText")
            assert "a.txt" in body and "notes.zip" in body, "the notice does not name the archive and its files"
        step("a zip of text files only: one notice that names it and its files, no row", text_zip)

        def no_temps():
            wait_for_js(pg, TEMPS.replace("return out; }", "return out.length === 0; }"), timeout=60000)
        step("no conv/gz~*.zip is left once nothing is loading", no_temps)
finally:
    r.close(); shutil.rmtree(d, ignore_errors=True)
for s in steps: print("  ", s)
fails = [s for s in steps if s[1] != "ok"]
print(("FAIL " if fails else "OK ") + "e2e_zip"); sys.exit(1 if fails else 0)
