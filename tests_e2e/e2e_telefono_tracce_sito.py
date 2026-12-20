"""The page writes the traces file of a table (PHONE-TRACES-SITE): in the Flow, a `.mzfeat` of the synthetic series opened in the Feature table view gets «Traces for phone»;
it reads every row's traces from the .mzidx of the series in OPFS through the table .wasm (`table_row_traces_set`), keeps `<table>.mztraces` in OPFS beside the Flow's tables and downloads it,
with the same bytes as `mzlab-cli table row --id all --traces --samples` (the samples/1 the page holds) (wasm = CLI; the app route `feat/table` `row_traces_set` = CLI is tests/test_feat_table_wasm.py). «Stop» drops a run.
At 390 px the control fits the width. Then the phone viewer (`?telefono=1`, same browser storage) draws the XIC slot of the table chosen alone: the traces come from OPFS, without the picker.
Needs cargo, wasm-bindgen and numpy (SKIP without, as the other Flow «This browser» tests). Run from the repo root: python3 tests_e2e/e2e_telefono_tracce_sito.py"""
# covers: flow/lazy/flow-views-features.js, TP_Mine/files/feat-worker.js, TP_Mine/files/feat-desktop-pool.js, mzlab/web/telefono-tabelle.js, mzlab/web/lang/en/phone.js
import hashlib, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402  (patches wait_for_function for the CSP)
from lib import free_port, wait_for_js  # noqa: E402

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + type(e).__name__ + " " + " ".join(str(e).split())[:900]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build the .wasm of the table"); sys.exit(0)
try:
    import numpy  # noqa: F401
except ImportError:
    print("SKIP numpy is needed for the synthetic series"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="tracce_sito_"))
def sh(*a): return subprocess.run(a, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout
data = tmp / "data"; data.mkdir()
sh(sys.executable, "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(data))
idx = sorted(p.name for p in data.glob("*.mzidx")); nat = tmp / "nat"; nat.mkdir()
sh("cargo", "run", "--release", "-q", "-p", "mzlab-feat-wasm", "--example", "native", "--", str(nat), *[str(data / n) for n in idx], "--recipe", '{"polarity":1,"mode":"family"}')
TABLE = nat / "series.mzfeat"; assert TABLE.exists(), list(nat.iterdir())
TRACES = nat / "series.mztraces"; WANT = b""
def cli_traces(samples):
    """the CLI's file for the samples/1 the page holds (the page proposes the types from the table's file stems + .mzML, the CLI without --samples from the names as recorded)"""
    global WANT
    (nat / "samples.json").write_text(samples)
    sh("cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "table", "row", str(TABLE), "--id", "all", "--samples", str(nat / "samples.json"), "--traces", "--index", str(data), "--out", str(TRACES))
    WANT = TRACES.read_bytes()

site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
sh(sys.executable, "tools/build_site.py", "--out", str(site))
from lib_sito import add_wasm; add_wasm(site)  # noqa: E402
from lib import build_feat; build_feat(site / "static", env)  # noqa: E402
served = site / "static" / "dati_tracce"; served.mkdir()
for n in idx: shutil.copy2(data / n, served / n)
shutil.copy2(TABLE, served / "series.mzfeat")

PORT = free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
U = f"http://127.0.0.1:{PORT}/"; errs = []
for _ in range(100):
    try: urllib.request.urlopen(U, timeout=2); break
    except OSError: threading.Event().wait(0.2)
PUT = """async (names) => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p, { create: true });
  for (const n of names) { const w = await (await d.getFileHandle(n, { create: true })).createWritable(); await (await fetch("static/dati_tracce/" + n)).body.pipeTo(w); }
}"""
SAMPLES = """async () => { const b = new Uint8Array(await (await fetch("static/dati_tracce/series.mzfeat")).arrayBuffer()), m = FLOW.featMeta(PIPEV.readFeat(b).meta);
  return (await PIPEQC.open({ base: QTOOLS.ctx.base, bytes: b, names: m.names, inputs: m.inputs, pol: m.pol, pool: async () => null })).samples; }"""
KEPT = """async () => { let d = await navigator.storage.getDirectory(); for (const p of ["mzlab", "flow", "live"]) d = await d.getDirectoryHandle(p);
  const h = await crypto.subtle.digest("SHA-256", await (await (await d.getFileHandle("series.mztraces")).getFile()).arrayBuffer());
  return [...new Uint8Array(h)].map(x => x.toString(16).padStart(2, "0")).join(""); }"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); ctx = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce", accept_downloads=True)
        ctx.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "GL Driver" not in m.text else None)
        pg.goto(U); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.QTOOLS", timeout=120000)
        pg.evaluate(PUT, idx)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        wait_for_js(pg, "window.FLOW && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-tabs input[type=file]')", timeout=120000)
        SAVE, SAY = ".flx-res [data-traces=save]", ".flx-res [data-traces=say]"

        def control():
            pg.set_input_files(".flx-tabs input[type=file]", str(TABLE))
            pg.wait_for_selector(".flx-res .flw-feat table", timeout=120000); pg.wait_for_selector(SAVE, timeout=30000)
            assert pg.inner_text(SAVE).strip() == "Traces for phone", pg.inner_text(SAVE)
            assert "phone viewer" in pg.get_attribute(SAVE, "title"), pg.get_attribute(SAVE, "title")
            assert pg.is_hidden(".flx-res [data-traces=stop]")
            cli_traces(pg.evaluate(SAMPLES))
        step("the Feature table view of a .mzfeat has «Traces for phone», its tooltip one sentence", control)

        def same_bytes():
            with pg.expect_download(timeout=180000) as dl: pg.click(SAVE)
            got = Path(dl.value.path()).read_bytes()
            assert dl.value.suggested_filename == "series.mztraces", dl.value.suggested_filename
            assert got == WANT, ("download differs from the CLI", len(got), len(WANT), got[:200], WANT[:200])
            wait_for_js(pg, f"document.querySelector('{SAY}').textContent.includes('saved')", timeout=30000)
            assert "series.mztraces saved" in pg.inner_text(SAY) and pg.is_hidden(".flx-res [data-traces=stop]") and pg.is_enabled(SAVE), pg.inner_text(SAY)
            assert pg.evaluate(KEPT) == hashlib.sha256(WANT).hexdigest(), "the copy in OPFS differs from the CLI"
        step("the file is downloaded and kept in OPFS with the bytes of mzlab-cli table row --id all --traces (same samples)", same_bytes)

        def stop():
            pg.click(SAVE); pg.wait_for_selector(".flx-res [data-traces=stop]:not([hidden])", timeout=10000); pg.click(".flx-res [data-traces=stop]")
            assert pg.inner_text(SAY) == "Stopped: no traces file was written.", pg.inner_text(SAY)
            assert pg.is_enabled(SAVE) and pg.is_hidden(".flx-res [data-traces=stop]")
        step("«Stop» drops the run and the line says that no file was written", stop)

        def narrow():
            pg.set_viewport_size({"width": 390, "height": 844}); pg.locator(SAVE).scroll_into_view_if_needed()
            r = pg.evaluate(f"(() => {{ const r = document.querySelector('{SAVE}').getBoundingClientRect(); return [r.left, r.right, r.height]; }})()")
            assert r[0] >= 0 and r[1] <= 390 and r[2] >= 24, r
            pg.set_viewport_size({"width": 1280, "height": 900})
        step("at 390 px the control fits the width", narrow)

        def isotopes():
            # ISO-FIT-TABLE: «Isotope fit» of the same view, one row per row and file, and its CSV with the bytes of the CLI's two steps
            iso = nat / "iso.json"
            sh("cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "table", "row", str(TABLE), "--id", "all", "--samples", str(nat / "samples.json"), "--traces", "--index", str(data), "--iso", "--out", str(iso))
            want = sh("cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "ion", "fit", str(iso), "--set", "formula=C10H12Cl2N2O,adduct=[M+H]+,format=csv")
            n = len(__import__("json").loads(iso.read_text())["spectra"])
            pg.fill(".flx-res [data-isob=formula]", "C10H12Cl2N2O"); pg.click(".flx-res [data-isob=run]")
            wait_for_js(pg, "document.querySelector('.flx-res [data-isob=table]')", timeout=420000)
            assert pg.evaluate("document.querySelectorAll('.flx-res [data-isob=table] tr').length") == n + 1, n
            with pg.expect_download(timeout=60000) as dl: pg.click(".flx-res [data-isob=csv]")
            assert dl.value.suggested_filename == "series.isotopes.csv", dl.value.suggested_filename
            got = Path(dl.value.path()).read_text(encoding="utf-8"); assert got == want, (got[:300], want[:300])
        step("«Isotope fit»: one row per row and file, the CSV is the one of table row --iso | ion fit", isotopes)

        def phone():
            q = ctx.new_page(); q.set_viewport_size({"width": 390, "height": 844})
            q.on("pageerror", lambda e: errs.append(str(e)))
            q.goto(U + "?telefono=1"); q.wait_for_selector("#phone:not([hidden])", timeout=30000)
            q.click("#phtables"); wait_for_js(q, "document.querySelector('#phview input[type=file]')", timeout=60000)
            q.set_input_files("#phview input[type=file]", str(TABLE))
            wait_for_js(q, "document.querySelectorAll('#phview .phv-tab').length === 9", timeout=60000)
            wait_for_js(q, "document.querySelector('#phview .tpsl-card[data-slot=xic] svg')", timeout=30000)
            assert q.evaluate("document.querySelectorAll('#phview .tpsl-card[data-slot=xic] svg path.tr').length") >= 2
            assert q.evaluate("document.documentElement.scrollWidth") <= 390, q.evaluate("document.documentElement.scrollWidth")
            q.close()
        step("the phone viewer finds the kept traces in OPFS: the table chosen alone draws its XIC", phone)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
