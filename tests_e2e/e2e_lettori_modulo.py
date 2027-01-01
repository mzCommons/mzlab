"""The readers modules, one per family (crates/mzlab-lettori-wasm, mzlab/web/lettori-worker.js, rule R of shell.js upload0) proved with a reader the engine already has: with ?lettori=modulo a synthetic Agilent .D folder
(tools/agilent_sintetico.py, no laboratory data) goes to the module, which writes its mzML in OPFS; the file enters the list as any mzML, gives the same TIC as the engine's own path, «Download .mzML» gives it
byte for byte as the engine writes it and without converting again, and nothing misses the engine (MZLAB_LR_MISS empty). Needs the site and both .wasm: python tools/build_site.py, tools/build_lettori_wasm.sh
(MZLAB_PIPE_SITE=<built site> reuses a site). Also the «aperti» module: an mzML with MS-Numpress arrays (built here: linear m/z, slof intensity) goes to it without ?lettori=modulo and gives the TIC and a spectrum
of its zlib twin within the codec's precision, and an mzXML (built here: 64-bit zlib peaks, with its index) that opens in the Data view with its TIC and a spectrum. Run from the repo root: python3 tests_e2e/e2e_lettori_modulo.py"""
# covers: mzlab/web/lettori-worker, mzlab/web/lettore-esterno, mzlab/web/carica-modulo, mzlab/web/nativo, mzlab/web/lettori, mzlab/web/shell.js
# covers: crates/mzlab-lettori, tools/build_lettori_wasm.sh, tools/moduli/lettori-
import os, shutil, socket, subprocess, sys, tempfile, threading
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib; from lib import wait_for_js, Steps  # noqa: F401  (patches wait_for_function for the CSP)
import agilent_sintetico
from formati_aperti import mzml_file, mzml_bins_file, mzxml_file, cdf_file  # noqa: E402

step = steps = Steps()

tmp = Path(tempfile.mkdtemp(prefix="lettori_"))
reuse = os.environ.get("MZLAB_PIPE_SITE")
site = Path(reuse) if reuse else tmp / "site"
if not reuse:
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
    from lib_sito import add_wasm; add_wasm(site)
    src = ROOT / "site" / "static" / "wasm-lettori"
    assert (src / "manifest.json").exists(), "build it: tools/build_lettori_wasm.sh site/static"
    shutil.copytree(src, site / "static" / "wasm-lettori", dirs_exist_ok=True)
N = 120
folder = agilent_sintetico.write(tmp / "serie", "uno.D", N)
top = folder.parent
lc_top = tmp / "lc"
agilent_sintetico.write_lcms(lc_top, "mrm.D", "mrm"); agilent_sintetico.write_lcms(lc_top, "perfil.D", "profile")
for nm, flag in (("npa", True), ("npb", False)):   # two folders of one mzML each: numpress and its zlib twin
    (tmp / nm).mkdir(); mzml_file(tmp / nm / "np.mzML", flag)
(tmp / "npt").mkdir()   # a numpress mzML cut after three quarters of its bytes: it opens with the spectra it holds and says how many are missing
(tmp / "npt" / "np.mzML").write_bytes((tmp / "npa" / "np.mzML").read_bytes()[:(tmp / "npa" / "np.mzML").stat().st_size * 3 // 4])
(tmp / "bins").mkdir(); BTIC = mzml_bins_file(tmp / "bins" / "b.mzML")   # one spectrum per drift bin
(tmp / "xml").mkdir(); XTIC = mzxml_file(tmp / "xml" / "x.mzXML")
(tmp / "xmlt").mkdir()   # the same mzXML cut in half: it opens with the scans it holds and its scanCount says how many are missing
(tmp / "xmlt" / "x.mzXML").write_bytes((tmp / "xml" / "x.mzXML").read_bytes()[:(tmp / "xml" / "x.mzXML").stat().st_size // 2])
(tmp / "pk").mkdir(); (tmp / "pkbad").mkdir()   # an mzPeak, and the same with one byte changed: it opens, and its row says that it is damaged
PEAK = bytearray((Path(__file__).resolve().parents[1] / "crates/mzlab-lettori/tests/data/mzpeak/synth_chunked.mzpeak").read_bytes())
(tmp / "pk" / "k.mzpeak").write_bytes(bytes(PEAK)); PEAK[17547] = 31; (tmp / "pkbad" / "k.mzpeak").write_bytes(bytes(PEAK))
(tmp / "cdf").mkdir(); CTIC = cdf_file(tmp / "cdf" / "c.cdf")
for d, src in (("xmlraw", "xml/x.mzXML"), ("cdfraw", "cdf/c.cdf"), ("mzmlraw", "npb/np.mzML")):   # the same three under the name of a maker's file
    (tmp / d).mkdir(); shutil.copy(tmp / src, tmp / d / "w.raw")

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):   # the server answers
    try: socket.create_connection(("127.0.0.1", PORT), 1).close(); break
    except OSError: threading.Event().wait(0.1)
errs = []; asked = []
LOAD = """async () => {
  const rb = await window.MZLAB_RUST_READY;
  await new Promise(r => setTimeout(r, 300));
  const tic = await (await fetch("api/chrom?k=0&level=1")).json();
  return { files: ST.files.map(x => x.name), native: rb.isNative("uno.mzML"), tic, miss: (window.MZLAB_LR_MISS || []).length, loaded: !!(window.LETTORI_MOD && window.LETTORI_MOD.loaded), kept: CONV.files.has("uno.mzML") };
}"""
MZML = """async () => {
  const rb = await window.MZLAB_RUST_READY, f = CONV.files.get("uno.mzML") || await rb.nativeToMzml("uno.mzML", 1 << 20, undefined, undefined);
  const b = new Uint8Array(await f.arrayBuffer()); let s = ""; for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768));
  return btoa(s);
}"""

def opened(pg):
    pg.set_input_files("#pickdir", str(top))
    pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
    pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
    pg.wait_for_function("E.files.some(f => !f._pre) && E.pending.length === 0", timeout=120000)

def page(b, query):
    pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.on("request", lambda r: asked.append(r.url) if "wasm-lettori/" in r.url else None)
    pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
    pg.goto(f"http://127.0.0.1:{PORT}/?{query.lstrip('&')}"); pg.wait_for_selector("#drop", timeout=120000)
    pg.wait_for_function("window.MZLAB_RUST_READY !== undefined", timeout=60000)
    return pg
res = {}
try:
    with sync_playwright() as p:
        b = p.chromium.launch(**({"executable_path": os.environ["MZLAB_CHROMIUM"]} if os.environ.get("MZLAB_CHROMIUM") else {}))
        eng = page(b, ""); mod = page(b, "&lettori=modulo")
        def engine_path():
            opened(eng); r = eng.evaluate(LOAD); assert r["files"] == ["uno.mzML"] and r["native"] and not r["loaded"], r
            res["eng"] = r; res["eng_mzml"] = eng.evaluate(MZML)
        step("without the parameter the engine reads the .D folder and the module is not started", engine_path)
        def module_path():
            opened(mod); r = mod.evaluate(LOAD); assert r["files"] == ["uno.mzML"] and not r["native"] and r["loaded"] and r["kept"], r
            res["mod"] = r; res["mod_mzml"] = mod.evaluate(MZML)
        step("with ?lettori=modulo the module writes the mzML and the file is listed as an mzML", module_path)
        def same_tic():
            assert res["mod"]["tic"] == res["eng"]["tic"] and len(res["mod"]["tic"].get("t", res["mod"]["tic"].get("rt", [1] * N))) > 0, (res["mod"]["tic"], res["eng"]["tic"])
        step("the TIC is the one of the engine's path", same_tic)
        def same_bytes():
            # the module (feature `estesi`) writes the indexed form of `mzlab-cli file convert` and the account `conversion/1` of its extended reader; the engine's wasm leaves both out for its size.
            # So compare the <mzML> element they share, without that one userParam (the spectra, the header and every other byte must match)
            import base64, re
            def core(b64):
                x = base64.b64decode(b64).decode("utf-8"); x = x[x.index("<mzML"):x.index("</mzML>")]
                return re.sub(r'<userParam name="mzLab conversion/1"[^>]*/>', "", x)
            assert core(res["mod_mzml"]) == core(res["eng_mzml"]) and len(res["mod_mzml"]) > 1000, (len(res["mod_mzml"]), len(res["eng_mzml"]))
        step("«Download .mzML» is the engine's mzML byte for byte, without converting again", same_bytes)
        def no_miss():
            assert res["mod"]["miss"] == 0 and res["eng"]["miss"] == 0, (res["mod"]["miss"], res["eng"]["miss"])
        step("MZLAB_LR_MISS is empty", no_miss)
        def one_module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0] for u in asked}
            assert "agilent" in fams and fams <= {"agilent", "manifest.json"}, asked
        step("only the module of the family (agilent) is downloaded, not sciex or thermo", one_module)
        def cancel():
            r = mod.evaluate("""async () => { const c = new AbortController(); c.abort(); try { await LETTORI_MOD.toMzml("agilent", [{ name: "a", blob: new Blob([]) }], 0, "x.mzML", undefined, c.signal); return "no"; } catch (e) { return e.cancelled ? "cancelled" : String(e); } }""")
            assert r == "cancelled", r
        step("a cancelled conversion stops", cancel)
        def lc_runs():
            lc = page(b, "&lettori=modulo")
            lc.set_input_files("#pickdir", str(lc_top))
            lc.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 2", timeout=120000)
            # the loading done: the reference is the engine's copy of the module's mzML (CONV.settle), the one in conv/ is gone
            lc.wait_for_function("UPBUSY === 0 && ['mrm.mzML', 'perfil.mzML'].every(n => CONV.files.get(n) && CONV.files.get(n).name === n)", timeout=120000)
            r = lc.evaluate("""async () => {
              const rb = await window.MZLAB_RUST_READY, out = {};
              for (const n of ["mrm.mzML", "perfil.mzML"]) {
                const f = CONV.files.get(n) || await rb.nativeToMzml(n, 1 << 20, undefined, undefined);
                out[n] = await f.text();
              }
              return { names: [...document.querySelectorAll("#flist .ldname")].map(t => t.textContent.trim()).filter(Boolean).sort(), mrm: out["mrm.mzML"], perfil: out["perfil.mzML"], miss: (window.MZLAB_LR_MISS || []).length };
            }""")
            assert r["names"] == ["mrm", "perfil"] and r["miss"] == 0, (r["names"], r["miss"])
            assert "SRM SIC Q1=301.1 Q3=150.05" in r["mrm"] and "SRM SIC Q1=301.1 Q3=200.05" in r["mrm"], "no SRM chromatograms"
            assert 'MS:1000130' in r["perfil"] and 'profile' in r["perfil"].lower(), "profile spectra, positive"
            assert 'spectrumList count="40"' in r["perfil"], "profile spectra"
        step("a QqQ MRM run and a Q-TOF profile run open through the module (SRM chromatograms, profile spectra)", lc_runs)
        def engine_after_module():
            pg = page(b, "")
            pg.evaluate("LETTORI_MOD.probe('agilent', [{ name: 'a.d/AcqData/x', blob: new Blob(['x']) }]).catch(() => 0)"); assert pg.evaluate("LETTORI_MOD.loaded")
            pg.set_input_files("#pickdir", str(lc_top))
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 2 && UPBUSY === 0", timeout=120000)
            r = pg.evaluate("(async () => { const rb = await window.MZLAB_RUST_READY; return ['mrm.mzML', 'perfil.mzML'].map(n => [rb.isNative(n), CONV.files.has(n)]); })()")
            assert r == [[True, False]] * 2, r
        step("the engine reads a .D folder also when the readers module is already up: nothing is converted", engine_after_module)
        # the numpress mzML: the engine refuses it, so the page sends it to the «aperti» module with no parameter
        NP = """async () => { const rb = await window.MZLAB_RUST_READY; await new Promise(r => setTimeout(r, 300));
          const tic = await (await fetch("api/chrom?k=0&level=1")).json(), sp = await (await fetch("api/spectrum?k=0&rt0=0.9&rt1=1.1&level=1&merge=0")).json();
          return { files: ST.files.map(x => x.name), tic, sp, miss: (window.MZLAB_LR_MISS || []).length }; }"""
        def one(folder):
            pg = page(b, ""); pg.set_input_files("#pickdir", str(tmp / folder))
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.some(f => !f._pre) && E.pending.length === 0", timeout=120000)
            return pg.evaluate(NP)
        def numpress_opens():
            res["npa"] = one("npa"); res["npb"] = one("npb")
            assert res["npa"]["files"] == ["np.mzML"] and res["npb"]["files"] == ["np.mzML"], (res["npa"]["files"], res["npb"]["files"])
        step("an mzML with numpress arrays opens (through the «aperti» module) like its zlib twin", numpress_opens)
        def numpress_same():
            a, c = res["npa"], res["npb"]
            ta = a["tic"].get("y"); tb = c["tic"].get("y")
            assert ta and tb and len(ta) == len(tb) == 40, (list(a["tic"])[:6], len(ta or []), len(tb or []))
            assert all(abs(x - y) <= 1e-3 * max(abs(y), 1) for x, y in zip(ta, tb)), (ta[:3], tb[:3])
            assert a["miss"] == 0 and c["miss"] == 0, (a["miss"], c["miss"])
            ka = [k for k in a["sp"] if isinstance(a["sp"][k], list) and len(a["sp"][k]) > 5]
            assert ka and ka == [k for k in c["sp"] if isinstance(c["sp"][k], list) and len(c["sp"][k]) > 5], (list(a["sp"]), list(c["sp"]))
            for k in ka:   # the spectrum: m/z to 1e-7, intensity to the precision of slof (1e-3 relative)
                assert len(a["sp"][k]) == len(c["sp"][k]) and all(abs(x - y) <= 1e-3 * max(abs(y), 1) for x, y in zip(a["sp"][k], c["sp"][k])), k
        step("its TIC equals the twin's within the codec precision and nothing misses the engine", numpress_same)
        # the numpress mzML is a sample read as it is (rust-nativo.js, the engine reads it through the module): the module never writes an mzML for it, «Download .mzML» writes the plain one on request
        MZNP = """async () => { const rb = await window.MZLAB_RUST_READY, f = await rb.nativeToMzml("np.mzML", 1 << 20, undefined, undefined), t = await f.text();
          return { writer: window.LETTORI_MOD.loaded, spectra: (t.match(/<spectrum /g) || []).length, numpress: /accession="MS:10027/.test(t), plain: t.includes("MS:1000574") }; }"""
        def numpress_as_is():
            pg = page(b, ""); pg.set_input_files("#pickdir", str(tmp / "npa"))
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.some(f => !f._pre) && E.pending.length === 0", timeout=120000)
            r = pg.evaluate(MZNP)
            assert r == {"writer": False, "spectra": 40, "numpress": False, "plain": True}, r
        step("a numpress mzML is read as it is (the module writes no mzML) and «Download .mzML» gives the plain one", numpress_as_is)
        def numpress_truncated():
            pg = page(b, ""); pg.set_input_files("#pickdir", str(tmp / "npt"))
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            pg.click("#opbtn")
            pg.wait_for_function("E.files.some(f => !f._pre) && E.pending.length === 0", timeout=120000)
            li = pg.locator("#flist .cvsum li[data-cvmiss]")
            assert li.count() == 1, pg.inner_text("#flist")
            n = int(li.get_attribute("data-cvmiss")); assert 0 < n < 40, n
        step("a truncated numpress mzML opens with the spectra it holds and its row says how many are missing", numpress_truncated)
        def bins_open():
            r = one("bins"); assert r["files"] == ["b.mzML"] and r["miss"] == 0, (r["files"], r["miss"])
            y = r["tic"].get("y"); assert y and len(y) == len(BTIC) and all(abs(a - b) <= 1e-6 * b for a, b in zip(y, BTIC)), (y and (len(y), y[:3]), BTIC[:3])
        step("an mzML with one spectrum per drift bin opens (through the «aperti» module) with one scan per frame", bins_open)
        def mzxml_opens():
            r = one("xml"); assert r["files"] == ["x.mzML"], r["files"]
            y = r["tic"].get("y"); assert y and len(y) == 40 and all(abs(a - b) <= 1e-4 * b for a, b in zip(y, XTIC)), (y and y[:3], XTIC[:3])
            assert r["miss"] == 0, r["miss"]
            ks = [k for k in r["sp"] if isinstance(r["sp"][k], list) and len(r["sp"][k]) > 5]; assert ks and all(len(r["sp"][k]) == 30 for k in ks), list(r["sp"])
        step("an mzXML opens in the Data view (through the «aperti» module) with its TIC and a spectrum", mzxml_opens)
        def mzxml_truncated():
            pg = page(b, ""); pg.set_input_files("#pickdir", str(tmp / "xmlt"))
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            pg.click("#opbtn")
            pg.wait_for_function("E.files.some(f => !f._pre) && E.pending.length === 0", timeout=120000)
            # the list is drawn again while the loading ends (the row can be absent for one frame): wait for the row and read its number in the same step
            wait_for_js(pg, "() => document.querySelectorAll('#flist .cvsum li[data-cvmiss]').length === 1")
            n = int(pg.get_attribute("#flist .cvsum li[data-cvmiss]", "data-cvmiss"))
            assert 15 <= n <= 25, (n, pg.inner_text("#flist"))
            # the Data list is drawn after the file is opened: an empty list is not yet a row without its notice
            wait_for_js(pg, "() => document.querySelectorAll('#dfiles [data-partial]').length === 1")
            chip = pg.locator('#dfiles [data-partial]')
            assert chip.count() == 1 and int(chip.get_attribute('data-partial')) == n, pg.inner_text('#dfiles')
            assert 'Read' in chip.inner_text() and '%' in chip.inner_text(), chip.inner_text()
            assert 'scans' in (chip.get_attribute('title') or ''), chip.get_attribute('title')
            # read as it is, like a cut mzML: the copy is to be made again, so the chip is no link to give the file away
            assert chip.get_attribute('href') is None and 'Check the copy' in chip.get_attribute('title'), chip.evaluate('e => e.outerHTML')
        step("an mzXML cut in half opens with the scans it holds and its row says how many are missing", mzxml_truncated)
        def mzpeak_damaged():
            pg = page(b, "")
            def load(d):
                pg.set_input_files("#pickdir", str(tmp / d))
                pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
                pg.click("#opbtn")
                pg.wait_for_function("E.files.some(f => !f._pre) && E.pending.length === 0", timeout=120000)
            load("pkbad")
            wait_for_js(pg, "() => document.querySelectorAll('#dfiles [data-partial]').length >= 1")
            chip = pg.locator('#dfiles [data-partial]').first
            assert chip.inner_text() == "Damaged" and "checksum" in (chip.get_attribute("title") or ""), chip.evaluate("e => e.outerHTML")
            assert "checksum" in pg.inner_text("#flist"), pg.inner_text("#flist")
            pg.reload(); pg.wait_for_function("window.MZLAB_RUST_READY !== undefined", timeout=60000)
            wait_for_js(pg, "() => document.querySelectorAll('#dfiles [data-partial]').length >= 1")
            pg = page(b, ""); load("pk")
            assert pg.locator('#dfiles [data-partial]').count() == 0, pg.inner_text("#dfiles")
        step("an mzPeak with a changed byte opens and says that it is damaged, also after a reload; the whole one says nothing", mzpeak_damaged)
        def cdf_opens():
            r = one("cdf"); assert r["files"] == ["c.mzML"], r["files"]
            y = r["tic"].get("y"); assert y and len(y) == 40 and all(abs(a - b) <= 1e-4 * b for a, b in zip(y, CTIC)), (y and y[:3], CTIC[:3])
            assert r["miss"] == 0, r["miss"]
            ks = [k for k in r["sp"] if isinstance(r["sp"][k], list) and len(r["sp"][k]) > 5]; assert ks and all(len(r["sp"][k]) == 30 for k in ks), list(r["sp"])
        step("an ANDI-MS .cdf opens in the Data view (through the «aperti» module) with its TIC and a spectrum", cdf_opens)
        def wrong_names():
            for d, right in (("xmlraw", "xml"), ("cdfraw", "cdf"), ("mzmlraw", "npb")):
                r, t = one(d), one(right)
                assert r["files"] == ["w.mzML"] and r["miss"] == 0, (d, r["files"], r["miss"])
                assert r["tic"]["y"] == t["tic"]["y"] and r["sp"] == t["sp"], d
            pg = page(b, ""); pg.set_input_files("#pick", str(tmp / "xmlraw" / "w.raw"))
            wait_for_js(pg, "() => /w\\.raw opened as w\\.mzXML/.test(document.body.innerText)", timeout=60000)
            pg.context.close(); pg = page(b, "")      # an mzML given again under its wrong name is the row it already has
            for n in (1, 2):
                pg.set_input_files("#pick", str(tmp / "mzmlraw" / "w.raw"))
                wait_for_js(pg, "() => ST.files.length && UPBUSY === 0 && !OPENNOW.busy()" if n == 1 else "() => /already loaded/.test(document.querySelector('#cartinfo').textContent)", timeout=60000)
            assert pg.evaluate("ST.files.map(x => x.name)") == ["w.mzML"], pg.evaluate("ST.files.map(x => x.name)")
            pg.context.close()
        step("an mzXML, a CDF and an mzML called .raw open as what they are, and the notice says so", wrong_names)
        def open_formats_as_they_are():
            data = ROOT / "crates" / "mzlab-lettori" / "tests" / "data" / "mzpeak"
            # read through the module with no mzML in between; the mzPeak with UV spectra alone is converted, so its spectrum of the detector stays
            for path, native in ((tmp / "xml" / "x.mzXML", True), (tmp / "cdf" / "c.cdf", True), (data / "synth_zstd.mzpeak", True), (data / "synth_uv.mzpeak", False),
                         *((ROOT / "crates" / "mzlab-lettori" / "tests" / "data" / "hdf5" / n, True) for n in ("synth.mzMLb", "synth_zstd.mzMLb", "synth.mz5"))):
                pg = page(b, ""); pg.set_input_files("#pick", str(path))
                pg.wait_for_function("ST.files.length === 1 && E.files.some(f => !f._pre) && E.pending.length === 0", timeout=120000)
                r = pg.evaluate("""async () => { const rb = await window.MZLAB_RUST_READY, n = ST.files[0].name, uv = await fetch("api/uvspec?k=0&rt0=0&rt1=1");
                  return { native: !!rb.isNative(n), converted: CONV.files.has(n), y: (await (await fetch("api/chrom?k=0&level=1")).json()).y.length, uv: uv.ok }; }""")
                assert r["native"] is native and r["converted"] is not native and r["y"] >= 2 and r["uv"] is not native, (path.name, r)
                pg.context.close()
        step("mzXML, ANDI, mzMLb, mz5 and mzPeak are read as they are, an mzPeak with UV keeps its UV spectrum", open_formats_as_they_are)
        def given_again():
            data = ROOT / "crates" / "mzlab-lettori" / "tests" / "data" / "mzpeak"
            names = "ST.files.map(x => x.name)"; calm = "UPBUSY === 0 && !OPENNOW.busy()"
            for pick, path, native in (("#pick", tmp / "xml" / "x.mzXML", True), ("#pick", tmp / "xmlraw" / "w.raw", True), ("#pick", tmp / "cdf" / "c.cdf", True), ("#pick", data / "synth_uv.mzpeak", False), ("#pickdir", top, True)):
                pg = page(b, ""); pg.set_input_files(pick, str(path))
                pg.wait_for_function(f"ST.files.length === 1 && E.files.length >= 1 && {calm}", timeout=120000)
                first = pg.evaluate(names)
                pg.evaluate("() => { window.__seen = 0; const put = CONVROWS.add.bind(CONVROWS); CONVROWS.add = (...a) => { window.__seen++; return put(...a); }; }")
                pg.set_input_files(pick, str(path))
                pg.wait_for_function(f"window.__seen > 0 && {calm}", timeout=60000)
                assert pg.evaluate(names) == first, (path.name, pg.evaluate(names))
                if native:      # removed by mistake and given again while the removal can still be undone
                    pg.evaluate("() => { window.__seen = 0; [...E.files].forEach(f => removeFile(f)); }")
                    assert pg.evaluate("E.files.every(f => f.gone)")
                    pg.set_input_files(pick, str(path))
                    pg.wait_for_function(f"window.__seen > 0 && {calm}", timeout=60000)
                    wait_for_js(pg, "() => E.files.some(f => !f.gone)", timeout=10000)
                    assert pg.evaluate(names) == first, (path.name, pg.evaluate(names))
                pg.context.close()
        step("a file or folder given again is not listed twice, and one just removed opens again", given_again)
        def open_formats_module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0] for u in asked}
            assert "aperti" in fams, asked
        step("the «aperti» module was downloaded", open_formats_module)
        b.close()
finally:
    srv.terminate()
for s in steps: print("  ", s)
errs = [e for e in errs if "GL Driver" not in e]
print("   errors:", errs[:5] if errs else "none")
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
