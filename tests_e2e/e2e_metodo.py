"""method/1 on the built site with the Rust engine: an mzML that names a .wiff by SHA-1 (as ProteoWizard writes it) is opened, then that .wiff arrives ALONE
(no .wiff.scan): it is not an error, the mzML gets the method of its sample (notice + /api/metodo source "wiff"); a .wiff nobody names still gets the usual notice. Synthetic files only
(tools/wiff_riferimento.py, tools/dati_sintetici.py). Needs the site and the .wasm like e2e_wiff.py (python tools/build_site.py)."""
# covers: mzlab/web/metodo-doc.js, mzlab/web/metodo-finestra.js, mzlab/web/metodo-incl.js, mzlab/web/metodo-registro.js
import hashlib, shutil, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT
sys.path.insert(0, str(ROOT / "tools"))
import numpy as np
import dati_sintetici as ds

from lib import free_port; PORT = free_port()
errs = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: print("  ", (name, "FAIL " + str(e)[:600]))

if not (ROOT / "site" / "index.html").exists() or not (ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ (with static/wasm) not built: python tools/build_site.py")); sys.exit(0)

D = Path(tempfile.mkdtemp(prefix="metodo_e2e_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(D)], check=True, capture_output=True)
sha = hashlib.sha1((D / "one.wiff").read_bytes()).hexdigest()
ds.full_scan(D / "named.mzML", 0, np.random.default_rng(1))
t = (D / "named.mzML").read_text(encoding="utf-8")
t = t.replace("<instrumentConfigurationList", f'<fileDescription><fileContent/><sourceFileList count="1"><sourceFile id="SF1" name="one.wiff" location="file:///x"><cvParam cvRef="MS" accession="MS:1000569" name="SHA-1" value="{sha}"/></sourceFile></sourceFileList></fileDescription><instrumentConfigurationList', 1)
(D / "named.mzML").write_text(t, encoding="utf-8")
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1)
JSON = """async u => { const r = await fetch(u); return { status: r.status, j: await r.json() }; }"""

try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=__import__("os").environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(viewport={"width": 1500, "height": 1200}); c.set_default_timeout(120000)
        pg = c.new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/")
        pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)
        pg.set_input_files("#pick", [str(D / "named.mzML")])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
        pg.evaluate("Array.from(document.querySelectorAll('#flist input[data-k=use]')).forEach(i => { if (!i.checked) i.click(); })")
        pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
        pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
        def none_yet():
            r = pg.evaluate(JSON, "api/metodo?k=0")
            assert r["status"] == 200 and r["j"]["source"] == "mzml", r
            m = r["j"]["method"]
            assert m["schema"] == "method/1" and m["origin"]["format"] == "mzml", r
        step("an mzML without method: /api/metodo builds method/1 from its header", none_yet)
        def lone_with_match():
            pg.set_input_files("#pick", [str(D / "one.wiff")])
            pg.wait_for_function("fetch('api/metodo?k=0').then(r => r.json()).then(j => j.source === 'wiff')", timeout=60000)
            # the notice is visible now and says the method was read (a note); an error would be a .fail block
            pg.wait_for_function("document.querySelector('#unopen') && document.querySelector('#unopen').innerText.includes('one.wiff')", timeout=60000)
            assert pg.locator("#unopen .fail").count() == 0, pg.inner_text("#unopen")
        step("a lone .wiff named by the open mzML is no error", lone_with_match)
        def route():
            r = pg.evaluate(JSON, "api/metodo?k=0")
            assert r["status"] == 200 and r["j"]["source"] == "wiff", r
            m = r["j"]["method"]
            assert m["schema"] == "method/1" and m["origin"]["format"] == "sciex-wiff" and m["origin"]["file"][0]["sha1"] == sha, m["origin"]
            assert m["origin"]["sample"] == 1, m["origin"]
        step("/api/metodo gives the method/1 of the .wiff sample", route)
        def window():
            pg.click("#np-method")
            pg.wait_for_function("document.querySelector('#bigdlg').innerText.includes('Method stored in the file')", timeout=60000)
            t = pg.inner_text("#bigdlg")
            assert "sciex-wiff" in t and "SHA-1 " + sha in t, t
            assert "()" not in t, t      # a file that names no serial number has no empty brackets
            pg.keyboard.press("Escape")
        step("the Method window shows the method stored in the file (method/1)", window)
        def lone_unnamed():
            pg.set_input_files("#pick", [str(D / "lonely.wiff")])
            pg.wait_for_function("document.querySelector('#unopen') && document.querySelector('#unopen').innerText.includes('lonely')", timeout=60000)
        step("a lone .wiff nobody names still gets the notice", lone_unnamed)
        def lone_in_wiff2():
            # a sample with the Wiff2SampleInfo of SCIEX OS: its spectra are in the .wiff2, which is never read
            import cfb_write, struct
            w2 = bytearray(126); struct.pack_into("<I", w2, 32, 1); struct.pack_into("<H", w2, 52, 56); w2[54:110] = b"01234567-89ab-cdef-0123-456789abcdef_0000000000000001234"
            tbl = bytearray(32) + struct.pack("<II", 1, 20) + bytes(8)
            cfb_write.write({"SampleSubtree/SampleIdxTable": bytes(tbl), "SampleSubtree/Sample1/Wiff2SampleInfo": bytes(w2)}, D / "sciexos.wiff")
            pg.set_input_files("#pick", [str(D / "sciexos.wiff")])
            pg.wait_for_function("document.querySelector('#unopen') && document.querySelector('#unopen').innerText.includes('.wiff2')", timeout=60000)
            t = pg.inner_text("#unopen"); assert "mzML" in t and "sciexos.wiff" in t, t
        step("a lone .wiff of SCIEX OS says its spectra are in the .wiff2", lone_in_wiff2)
        def same_name():
            # the file is removed, then another one that names no .wiff takes its name
            (D / "other").mkdir(); ds.full_scan(D / "other" / "named.mzML", 0, np.random.default_rng(2))
            pg.evaluate("document.querySelector('#flist [data-rm]').click()"); pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length === 0", timeout=60000)
            pg.set_input_files("#pick", [str(D / "other" / "named.mzML")]); pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length === 1", timeout=60000)
            pg.evaluate("Array.from(document.querySelectorAll('#flist input[data-k=use]')).forEach(i => { if (!i.checked) i.click(); })")
            if pg.locator("#opbtn").is_visible(): pg.click("#opbtn")
            pg.wait_for_function("E.files.length === 1 && E.pending.length === 0", timeout=120000)
            r = pg.evaluate(JSON, "api/metodo?k=0"); assert r["status"] == 200 and r["j"]["source"] == "mzml", r["j"].get("source")
        step("another file with the name of a removed one does not show the method of the .wiff", same_name)
        def noerr():
            assert not errs, errs
        step("no page error", noerr)
        b.close()
finally:
    srv.terminate()
    shutil.rmtree(D, ignore_errors=True)
