"""An Agilent MassHunter .D folder loaded with «Load a folder» (cartella-carica.js + agilent-d.js), on the built site with the Rust engine and WITHOUT Pyodide: the folder becomes one mzML (named like the folder), listed and indexed like any file, with its TIC; a .D without MSPeak.bin gives a notice;
two .D folders give two files. Synthetic folders of tools/agilent_sintetico.py (no laboratory data).
Needs the site and the .wasm: python tools/build_site.py; the .wasm is built here when cargo and wasm-bindgen exist (the CI builds it in site/static/wasm)."""
# covers: mzlab/web/agilent-d.js, tools/agilent_sintetico.py, mzlab/web/rust-nativo, mzlab/web/nativo
import os, shutil, struct, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, wait_for_js
sys.path.insert(0, str(ROOT / "tools"))
import agilent_sintetico
sys.path.insert(0, str(ROOT / "tests_e2e"))
import synth

from lib import free_port; PORT = free_port()
errs = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: print("  ", (name, "FAIL " + str(e)[:600]))

wasm = ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js"
if not (ROOT / "site" / "index.html").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/build_site.py")); sys.exit(0)
if not wasm.exists():
    if shutil.which("cargo") and shutil.which("wasm-bindgen"):
        subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm"], cwd=ROOT, check=True)
        subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(wasm.parent), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm"], cwd=ROOT, check=True)
    else:
        print("  ", ("wasm", "FAIL site/static/wasm missing and no cargo + wasm-bindgen to build it")); sys.exit(0)

D = Path(tempfile.mkdtemp(prefix="agilent_e2e_"))
top = D / "serie"
agilent_sintetico.write(top, "uno.D", 120)
agilent_sintetico.write(top / "sub", "due.D", 90)
broken = agilent_sintetico.write(top, "rotto.D", 30)
(broken / "AcqData/MSPeak.bin").unlink()
damaged = agilent_sintetico.write(top, "danno.D", 30)
pk = damaged / "AcqData/MSPeak.bin"; raw = bytearray(pk.read_bytes())
raw[68 + 10 * 64 + 32:68 + 10 * 64 + 40] = struct.pack("<d", float("nan")); pk.write_bytes(bytes(raw))      # scan 11 does not decode
badrec = agilent_sintetico.write(top, "guasto.D", 30)
ix = badrec / "AcqData/MSScan.bin"; raw = bytearray(ix.read_bytes())
at = 160 + 5 * agilent_sintetico.REC.size + 12; raw[at:at + 8] = struct.pack("<d", float("nan")); ix.write_bytes(bytes(raw))      # index record 6 has no time
mixed = agilent_sintetico.write_lcms(top, "misto.D", "mixed", 20)
(mixed / "AcqData/MSPeak.bin").unlink()      # its MRM visits are gone, its profile scans are there
noindex = agilent_sintetico.write(top, "senza.D", 30)
(noindex / "AcqData/MSScan.bin").unlink()
synth.write_full(top / "mix.mzML", 5, seed=1)
agilent_sintetico.write_old(top)
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
def pyodide(reqs): return [u for u in reqs if "/pyodide/" in u or u.endswith("mzlab.zip")]
def names(pg): return pg.evaluate("Array.from(document.querySelectorAll('#flist tr:not(.grp)')).slice(1).map(tr=>tr.children[1].textContent.trim().split(' ')[0])")

try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(viewport={"width": 1500, "height": 1800}); c.set_default_timeout(120000); reqs = []
        c.on("request", lambda r: reqs.append(r.url)); pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/")
        pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)
        def folder():
            pg.set_input_files("#pickdir", str(top))
            try: pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 7", timeout=120000)
            except Exception as e:      # say why a row is missing (a failed conversion keeps its message in CONVROWS and in the loading box)
                st = pg.evaluate("() => ({ files: ST.files.map(f => f.name), conv: CONVROWS.rows.map(r => r.name + ':' + r.state + (r.msg ? ' [' + r.msg + ']' : '')), up: (document.querySelector('#up') || {}).innerText })")
                raise AssertionError(f"{str(e)[:120]} | {st}") from None
            n = sorted(names(pg)); assert n == ["danno", "due", "guasto", "misto", "mix", "uno", "vecchia"], n
        step("a folder with five .D runs (one with a scan that does not decode, one with a damaged index record, one without MSPeak.bin), an older .D with only data.ms and an mzML lists seven files", folder)
        def notice():
            # the rows are in the list before the last folder is read: its notice and the state of the rows come at the end of the load
            wait_for_js(pg, "UPBUSY === 0 && !CONVROWS.running().length", 120000)
            t = pg.inner_text("#unopen")
            assert "rotto.D" in t and "AcqData/MSPeak.bin" in t, t
            assert "senza.D" in t and "AcqData/MSScan.bin is missing" in t, t
        step("a .D without its spectra and one without its index get a notice that names the missing file", notice)
        def halfMixed():
            r = pg.evaluate("() => { const r = CONVROWS.rows.find(r => r.name.startsWith('misto')); return r && { s: r.state, t: CONVROWS.label(r) }; }")
            assert r and r["s"] == "done", r
            assert "10 of 20 scans, AcqData/MSPeak.bin is missing" in r["t"], r
        step("the .D of visits and profiles without MSPeak.bin loads its profiles, its row names the missing file", halfMixed)
        def damaged():
            r = pg.evaluate("() => { const r = CONVROWS.rows.find(r => r.name.startsWith('danno')); return r && { s: r.state, t: CONVROWS.label(r) }; }")
            assert r and r["s"] == "done", r
            assert "1 of 30 scans damaged" in r["t"] or "1 of 30 scans danneggiate" in r["t"], r      # the scan left out stays in the list with no points
        step("the .D with one scan that does not decode loads, its row counts the scan left out", damaged)
        def badRecord():
            r = pg.evaluate("() => { const r = CONVROWS.rows.find(r => r.name.startsWith('guasto')); return r && { s: r.state, t: CONVROWS.label(r) }; }")
            assert r and r["s"] == "done", r
            assert "29 of 30 scans, 1 damaged records left out" in r["t"], r
        step("the .D with a damaged index record loads, its row says the record left out (not a file that ends early)", badRecord)
        def tidy():
            pg.wait_for_function("document.querySelector('#cartinfo').hidden || !document.querySelector('#cartinfo').textContent", timeout=60000)       # «Folder …: n files to load» goes away when the load is done
            assert "Drop files here" in pg.inner_text("#drop")
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && !document.querySelector('#samptab').hidden", 60000)
            pg.wait_for_selector("#dpanels .pnl canvas", timeout=120000)      # the first file read opens by itself, the others wait in the list
            assert pg.evaluate("document.querySelectorAll('#flist input[data-k=use]').length") >= 4      # the others wait in the list
        step("loaded: no leftover «files to load» line, the drop text back, the first file open, the others listed", tidy)
        def tic():
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            # the files open in the order they are read: the converted run is found by its name
            k = pg.evaluate("E.files.find(f => !f.gone && (f.file === 'uno.mzML' || f.file === 'due.mzML')).k")
            r = pg.evaluate("""async u => { const r = await fetch(u); return { status: r.status, j: await r.json() }; }""", f"api/chrom?k={k}&level=1")
            j = r["j"]; assert r["status"] == 200, r
            y = j["y"]; t = j["rt"]
            assert len(y) in (90, 120) and max(y) > 5 * min(y), (len(y), min(y), max(y))
            assert 3.0 <= min(t) and max(t) <= 3.41, (min(t), max(t))
        step("the converted run answers the TIC route", tic)
        def noPyodide():
            assert not pyodide(reqs), pyodide(reqs)[:3]
        step("Pyodide is never requested", noPyodide)
        c.close(); b.close()
finally:
    srv.terminate()
    shutil.rmtree(D, ignore_errors=True)
for e in errs: print("  ", e)
sys.exit(1 if errs else 0)
