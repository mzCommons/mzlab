"""«Export for AMDIS…» of the chromatogram menu: a synthetic GC/MS .D (EI) with four integrated peaks writes the MSP library of the engine (same text as `spectrum export --format amdis`); a chart without an integrated peak is grey with the reason.
Needs the site and the .wasm, as e2e_agilent.py."""
# covers: mzlab/web/amdis-azione.js, mzlab/web/workflow.js, tools/agilent_sintetico.py
import os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from unittest.mock import patch
from playwright.sync_api import sync_playwright
from lib import ROOT, Steps, bar, open_first, open_xic, ready
sys.path.insert(0, str(ROOT / "tools"))
import agilent_sintetico
sys.path.insert(0, str(ROOT / "tests_e2e"))
import synth

from lib import free_port; PORT = free_port()
errs = []
step = Steps(show=True)

wasm = ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js"
if not (ROOT / "site" / "index.html").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/build_site.py")); sys.exit(0)
if not wasm.exists():
    if shutil.which("cargo") and shutil.which("wasm-bindgen"):
        subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm"], cwd=ROOT, check=True)
        subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(wasm.parent), "target/wasm32-unknown-unknown/release/mzlab_wasm.wasm"], cwd=ROOT, check=True)
    else:
        print("  ", ("wasm", "FAIL site/static/wasm missing and no cargo + wasm-bindgen to build it")); sys.exit(0)

D = Path(tempfile.mkdtemp(prefix="amdis_e2e_"))
top = D / "serie"
# Both ions have two peaks. Only the middle scan is shared.
scans = agilent_sintetico.scans(101)
ions = [str(m) for m, _ in scans[0][1][1:3]]
earlier = [(t - 0.4, [*pts[:2], scans[0][1][2], pts[3]]) for t, pts in scans[:-1]]
later = [(t + 0.4, [pts[0], scans[0][1][1], *pts[2:]]) for t, pts in scans[1:]]
run = earlier + scans + later
with patch.object(agilent_sintetico, "scans", return_value=run):
    agilent_sintetico.write_old(top, "gcsynth.D", len(run), gc=True)
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1); break
    except Exception: srv.poll() is None or sys.exit("server did not start"); threading.Event().wait(0.1)
CHROM = "E.panels.find(p=>p.type==='chrom')"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(viewport={"width": 1500, "height": 1800}, accept_downloads=True); c.set_default_timeout(120000); pg = c.new_page()
        pg.on("pageerror", lambda e: errs.append(("pageerror", str(e))))
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined", timeout=60000)
        # the bar can ask while the file is still being read (`_pre`): the answer must come all the same once the file is open
        pg.evaluate("window.askedEarly = 0; setInterval(() => { if (E.files[0]?._pre) { window.askedEarly++; EI_FILES.any(); } }, 5)")
        pg.set_input_files("#pickdir", str(top / "gcsynth.D"))
        pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= 1 && {CHROM} && {CHROM}._a && {CHROM}._a.sr && {CHROM}._a.sr.length && E.files.some(f => f && !f.gone)", timeout=120000)      # the chart is drawn from the engine's session before the page's file list holds the file
        ctx = f"(()=>{{const p={CHROM};return {{view:'chrom',p,k:p._a.sr[0].k,x:0}}}})()"
        why = lambda: pg.evaluate(f"(()=>{{const c={ctx};return AZIONI.why(AZIONI.get('chrom.exportAmdis'),c)}})()")
        def grey_without_peaks():
            assert pg.evaluate("!!AZIONI.get('chrom.exportAmdis')"), "the action is registered"
            assert "No integrated peak" in why(), why()
        step("a chart without an integrated peak: grey, with the reason", grey_without_peaks)
        def writes_the_library():
            # the file of the first line of the chart; what the page holds goes in the message if that line names no open file
            held = pg.evaluate(f"(()=>{{const p={CHROM},s=p._a.sr[0];return [s.k, Object.keys(s).slice(0, 12), E.files.filter(Boolean).map(f => [f.k, f.gone, f.label])]}})()")
            assert any(f[0] == held[0] for f in held[2]), ("the first line of the chart names no open file", held)
            open_first(pg)
            ready(pg)
            open_xic(pg)
            pg.fill("#xic-mz", ions[0])
            pg.click("#xic-add")
            pg.locator("#xic-rows input").nth(1).fill(ions[1])
            pg.click("#xic-go")
            ready(pg)
            xic = "E.panels.find(p => p.type === 'xic')"
            pg.wait_for_function(f"{xic}?._a?.sr.length === 2")
            bar(pg, ".pnl.xic", "iall", keep=True)
            pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('int.menu.all')")).first.click()
            pg.wait_for_function(f"{xic}.ints.length === 4", timeout=30000)
            first = pg.evaluate(f"{xic}.ints[0].name")
            pg.evaluate(f"{xic}.cv.focus()")
            pg.keyboard.press("Shift+F10")
            pg.wait_for_selector("#ctx [data-azione]")
            entry = pg.locator('#ctx [data-azione="chrom.exportAmdis"]')
            if not entry.count():
                pg.locator('#ctx [data-azione="menu.more"]').press("Enter")
            entry.wait_for(timeout=5000)
            with pg.expect_download() as d:
                entry.press("Enter")
            t = Path(d.value.path()).read_text()
            assert d.value.suggested_filename.endswith("_amdis.msp"), d.value.suggested_filename
            assert first and t.startswith(f"Name: {first}\nRT: ")
            names = [line for line in t.splitlines() if line.startswith("Name: ")]
            assert len(names) == len(set(names)) == 3
            assert sorted(float(line[4:]) for line in t.splitlines() if line.startswith("RT: ")) == [2.8, 3.2, 3.6]
            assert t.count("Num Peaks: ") == 3 and "; " in t
        def known_as_ei():
            pg.wait_for_function("EI_FILES.any()", timeout=20000)
            assert pg.evaluate("askedEarly") > 0, "the file was never seen while it was being read: the test does not try the case"
        step("a file asked about while it was being read is known as EI once open", known_as_ei)
        step("four XIC peaks on three scans: the AMDIS library has three distinct records", writes_the_library)
        def msp_of_an_ei_file():
            # the MSP of the MS/MS of a GC file: no [M+H]+ is assumed, the record says EI; another file keeps the ion of its polarity
            text = lambda f: pg.evaluate("async f => { const get = window.dl; let t = ''; window.dl = async (_, parts) => { for await (const x of parts) t += x; };"
                                         " try { await WORKFLOW.exportQueriesMsp([{ key: 0, rt: 5, prec: 120.1, peaks: [[91, 999]] }], f === 'ei' ? E.files.find(x => /gcsynth/.test(x.file)) : { file: f }); for (let i = 0; i < 100 && !t; i++) await new Promise(r => setTimeout(r, 50)); }"
                                         " finally { window.dl = get; } return t; }", f)
            ei, other = text("ei"), text("lc.mzML")
            assert "IONIZATION: EI" in ei and "PRECURSORMZ: 120.1" in ei and "PRECURSORTYPE" not in ei, ei
            assert "PRECURSORTYPE: [M+H]+" in other and "IONIZATION" not in other, other
        step("the MSP of an EI file: no assumed ion", msp_of_an_ei_file)
        def follows_the_name():
            # an LC file opened after the EI one takes its place once that one is removed and its storage freed
            synth.write_full(D / "lc_after.mzML", 5)
            pg.set_input_files("#pick", str(D / "lc_after.mzML"))
            pg.wait_for_function("E.files.some(f => !f.gone && /lc_after/.test(f.file)) && !OPENNOW.busy()", timeout=120000)
            pg.evaluate("window.dispatchEvent(new CustomEvent('mzlab-index', { detail: { name: 'x' } }))")
            pg.wait_for_function("EI_FILES.any()", timeout=60000)
            pg.evaluate("(async () => { const r = fileRemoval(E.files.find(f => /gcsynth/.test(f.file))); r.take(); await r.free(); await reindexAfterFree(); })()")
            pg.wait_for_function("E.files.length && /lc_after/.test(E.files.find(f => f.k === 0).file)", timeout=60000)
            pg.evaluate("E.files[0].vis = true")
            assert not pg.evaluate("EI_FILES.any()"), "the file that took the place of the EI one is not EI"
        step("the EI file removed: the file that takes its place is not taken for EI", follows_the_name)
        b.close()
finally:
    srv.terminate()
    shutil.rmtree(D, ignore_errors=True)
for e in errs: print("  ", e)
sys.exit(1 if errs else 0)
