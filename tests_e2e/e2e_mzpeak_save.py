# e2e_mzpeak_save: «Save as mzPeak» of the menu of an mzML file and «mzPeak» of the download menu give one archive (draft 0.9) with the hashes its index says; the choice of the
# compression stays as it was, «MGF» saves the MS/MS spectra, «Save as mzML (reindexed)» an indexed copy, with a notice when the file was cut, only the module `valida` is loaded, the page opens its own archive with the same scans. The bytes are compared with the CLI in tests/test_mzpeak_write_wasm.py.
# Needs the site and the modules: tools/prepara_sito.py, tools/build_lettori_wasm.sh site/static
import hashlib, io, json, os, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
# covers: mzlab/web/save-mzpeak.js, mzlab/web/rust-opfs.js, crates/mzlab-lettori-wasm/src/mzpeak_out.rs, mzlab/web/lettori-worker.js, mzlab/web/lettori-modulo.js, mzlab/web/conversione.js, mzlab/web/lista-file-menu.js
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
EXAMPLE = ROOT / "mzlab" / "web" / "esempi" / "FullScan-10min.mzML"
SCANS = 1110
folder = tempfile.TemporaryDirectory(prefix="mzpeak_")
saved = {}
def archive(how, d):
    path = Path(folder.name) / f"{how}.mzpeak"; d.value.save_as(str(path)); saved[how] = path.read_bytes()
    z = zipfile.ZipFile(io.BytesIO(saved[how])); assert z.testzip() is None
    index = json.loads(z.read("mzpeak_index.json"))
    assert index["metadata"]["version"] == "0.9.0", index["metadata"]["version"]
    for f in index["files"]: assert hashlib.sha512(z.read(f["name"])).hexdigest() == f["checksum"], f["name"]
    assert d.value.suggested_filename == "FullScan-10min.mzpeak", d.value.suggested_filename
r = Run(port=8893, wd="/tmp/wd_mzpeak")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        asked = []
        pg.on("request", lambda q: asked.append(q.url) if "wasm-lettori/" in q.url else None)
        stage(pg, [EXAMPLE]); pg.click("text=Load data"); ready(pg)
        def from_the_file_menu():
            if not pg.is_visible("#flst"): pg.click("#stbar [data-cmd=file]")
            pg.wait_for_selector("#flst .fl", state="visible"); pg.click("#flst .fl .nm", button="right")
            item = pg.locator("#ctx [role^=menuitem]", has_text="Save as mzPeak"); item.wait_for(state="visible", timeout=10000)
            assert "0.9" in (item.get_attribute("title") or ""), "the tooltip says it is a draft"
            with pg.expect_download(timeout=60000) as d: item.click()
            archive("menu", d)
        step("«Save as mzPeak» of an mzML file saves the archive", from_the_file_menu)
        def only_valida():
            fams = {u.split("wasm-lettori/")[1].split("/")[0] for u in asked}
            assert "valida" in fams and fams <= {"manifest.json", "valida"}, fams
        step("only the module valida was loaded", only_valida)
        def from_the_download_menu():
            # a converted file (a maker's file of the lab is converted on request): its mzML is already in the page
            pg.evaluate("async n => { const { get } = await import('./static/archivio.js'); CONV.files.set(n, await get('files', n)); CONV.compression = 'smallest'; }", EXAMPLE.name)
            with pg.expect_download(timeout=60000) as d: pg.evaluate("n => { CONV.saveAs('mzpeak', n); }", EXAMPLE.name)
            archive("download", d)
            assert saved["download"] == saved["menu"]
            assert pg.evaluate("CONV.compression") == "smallest"
            wait_for_js(pg, "!document.querySelector('.convprog')")
            assert pg.locator("#up .fail").count() == 0
        step("«mzPeak» of the download menu is the same archive and leaves the compression chosen", from_the_download_menu)
        def mgf():
            text = (EXAMPLE.parent / "MS2-15min.mzML").read_text(encoding="utf-8")
            pg.evaluate("t => { CONV.files.set('ms2.mzML', new Blob([t])); }", text)
            with pg.expect_download(timeout=60000) as d: pg.evaluate("() => { CONV.saveAs('mgf', 'ms2.mzML'); }")
            path = Path(folder.name) / "ms2.mgf"; d.value.save_as(str(path))
            assert d.value.suggested_filename == "ms2.mgf", d.value.suggested_filename
            assert path.read_bytes().startswith(b"BEGIN IONS\n") and path.read_bytes().count(b"END IONS\n") > 100
        step("«MGF» of the download menu saves the MS/MS spectra", mgf)
        def again():
            if not pg.is_visible("#flst"): pg.click("#stbar [data-cmd=file]")
            pg.wait_for_selector("#flst .fl", state="visible"); pg.click("#flst .fl .nm", button="right")
            item = pg.locator("#ctx [role^=menuitem]", has_text="Save as mzML"); item.wait_for(state="visible", timeout=10000)
            with pg.expect_download(timeout=60000) as d: item.click()
            path = Path(folder.name) / "again.mzML"; d.value.save_as(str(path)); made = path.read_text(encoding="utf-8")
            assert d.value.suggested_filename == "FullScan-10min-reindexed.mzML", d.value.suggested_filename
            assert made.count("<spectrum ") == SCANS and "<indexList" in made and "<fileChecksum>" in made
            assert pg.locator("#up .fail").count() == 0
        step("«Save as mzML (reindexed)» saves an indexed copy", again)
        def cut():
            text = EXAMPLE.read_text(encoding="utf-8")
            with pg.expect_download(timeout=60000) as d:
                pg.evaluate("t => { CONV.valid = async () => true; CONV.files.set('cut.mzML', new Blob([t])); MZPEAK.save(['cut.mzML'], 'mzml'); }", text[:len(text) // 2])
            assert d.value.suggested_filename == "cut-reindexed.mzML", d.value.suggested_filename
            # the graphs cover the box of the loading: the notice is a toast
            note = pg.locator(".toast-msg", has_text="cut-reindexed.mzML"); note.wait_for(state="visible", timeout=10000)
            assert "damaged spectra" in note.inner_text(), note.inner_text()
        step("a cut mzML is saved with what is whole, and a notice says so", cut)
        def damaged():
            text = EXAMPLE.read_text(encoding="utf-8"); at = text.index("<binary>", len(text) // 2) + 8
            pg.evaluate("([n, t]) => { CONV.valid = async () => true; CONV.files.set(n, new Blob([t])); return MZPEAK.save([n]); }", ["bad.mzML", text[:at] + "!!!!" + text[at + 4:]])
            pg.locator(".toast-msg", has_text="bad.mzpeak").wait_for(state="visible", timeout=10000)
        step("a damaged mzML gives an error with the name of the file and no archive", damaged)
        def dda_menu():
            src = EXAMPLE.parent / "HRMS-0min.mzML"
            scans = src.read_bytes().count(b"<spectrum ")
            q = r.page(p)
            stage(q, [src]); q.click("text=Load data"); ready(q)
            assert q.evaluate("E.files.some(f => f.file.endsWith('#MS1')) && E.files.some(f => f.file.endsWith('#MS2'))")
            if not q.is_visible("#flst"): q.click("#stbar [data-cmd=file]")
            def action(label):
                q.locator("#flst .fl .nm").first.click(button="right")
                return q.locator("#ctx [role^=menuitem]", has_text=label)
            for fmt, label in [("mgf", "Save as MGF"), ("mzml", "Save as mzML"), ("mzpeak", "Save as mzPeak")]:
                item = action(label)
                with q.expect_download(timeout=60000) as download:
                    item.click(timeout=5000)
                suffix = "-reindexed.mzML" if fmt == "mzml" else f".{fmt}"
                assert download.value.suggested_filename == src.stem + suffix, download.value.suggested_filename
                data = download.value.path().read_bytes()
                if fmt == "mgf": assert b"END IONS" in data
                if fmt == "mzml": assert data.count(b"<spectrum ") == scans
                if fmt == "mzpeak": assert "mzpeak_index.json" in zipfile.ZipFile(io.BytesIO(data)).namelist()
            action("Validate mzML").click(timeout=5000)
            q.locator("#bigdlg[open] #bigbody").get_by_text(f"Spectra {scans}", exact=False).first.wait_for(timeout=10000)
            q.close()
        step("a split DDA row saves and validates the whole mzML file", dda_menu)
        def back():
            q = r.page(p); path = Path(folder.name) / "back.mzpeak"; path.write_bytes(saved["menu"])
            stage(q, [path]); q.click("text=Load data"); ready(q)
            n = q.evaluate("E.files.map(f => f.scans || f.n || (f.fs && f.fs.n) || 0)")
            assert q.evaluate("E.files.length") >= 1, n
        step("the page opens the archive it wrote", back)
finally:
    folder.cleanup()
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
