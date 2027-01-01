"""Desktop shim in Chromium, without Tauri: the page of the desktop (dist/, made by prepare.py), the shim and the native worker against the real native engine
(`cargo run --example serve`, the mzlab:// protocol over HTTP), with a fake `window.__TAURI__` for the file dialog. The answers of every route the page asks of
its engine equal the Python reference's (tests_e2e/pyref.py); nothing is left to Python (window.MZLAB_LR_MISS stays empty, the app carries none). Run from
the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim.py"""
import json, os, re, shutil, subprocess, sys, tempfile, threading, time, urllib.request
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import lib  # noqa: F401,E402  (its wait_for_function polls: the page CSP forbids eval)
from pyref import PyRef; from golden_ref import with_lines  # noqa: E402,E702
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
EX = ROOT / "mzlab" / "web" / "esempi"
LR_FILES = [EX / "FullScan-10min.mzML", EX / "FullScan-30min.mzML", EX / "MS2-15min.mzML", EX / "MRM-Std-2.4ppm.mzML"]
from lib_hr import synth  # noqa: E402  (synthetic high-resolution DDA files)
HR_FILES = [synth("shimhr") / "HR_DDA-Exploris-t30.mzML", synth("shimhr") / "HR_DDA-Fusion-t30.mzML"]
import math  # noqa: E402
sys.path.insert(0, str(ROOT / "tools")); import wiff_riferimento as wr  # noqa: E402  (synthetic .wiff pair with a DAD: peak at 260 nm, 1.0 min)
WIFF_DIR = Path(tempfile.mkdtemp(prefix="mzlab-dad-"))
_ts = [0.05 * k for k in range(40)]
_w = wr.Writer(); _w.sample(1, [("scan", [(100 + k, 50 + k)], 1000.0 * k, 50.0 + k) for k in range(40)], {"Experiment0/ExperimentHeader": wr.header(15, 30.0)},
                            dad=(_ts, 200.0, 1.0, [[10 + 400 * math.exp(-((j - 60) / 12) ** 2) * math.exp(-((t - 1.0) / 0.2) ** 2) for j in range(201)] for t in _ts])); _w.save(WIFF_DIR, "uv")
WIFF_FILES = [WIFF_DIR / "uv.wiff", WIFF_DIR / "uv.wiff.scan"]
RAW_DIR = Path(tempfile.mkdtemp(prefix="mzlab-raw-"))                  # a synthetic Thermo .raw (crates/mzlab-lettori examples/synthetic, invented numbers)
subprocess.run(["cargo", "run", "-q", "-p", "mzlab-lettori", "--example", "synthetic", "--", str(RAW_DIR)], cwd=ROOT, check=True)
RAW_FILE = RAW_DIR / "thermo" / "synt.raw"
import agilent_sintetico  # noqa: E402  (synthetic Agilent .D folders, invented numbers)
D_DIR = Path(tempfile.mkdtemp(prefix="mzlab-d-")) / "serie"
agilent_sintetico.write(D_DIR, "uno.D", 120); agilent_sintetico.write(D_DIR / "sub", "due.D", 90)
import gzip, shimadzu_sintetico  # noqa: E402,E401
from formati_aperti import mzml_file, mzxml_file, cdf_file  # noqa: E402  (one synthetic file of each type only a readers module reads on the site, and a Numpress mzML)
MOD_DIR = Path(tempfile.mkdtemp(prefix="mzlab-mod-"))
mzml_file(MOD_DIR / "np.mzML", True); mzml_file(MOD_DIR / "zl.mzML", False); mzxml_file(MOD_DIR / "xm.mzXML"); cdf_file(MOD_DIR / "an.cdf"); cdf_file(MOD_DIR / "nc.nc")
for d, src in (("wx.raw", "xm.mzXML"), ("wm.raw", "zl.mzML"), ("wc.raw", "an.cdf")): shutil.copy(MOD_DIR / src, MOD_DIR / d)   # the name of a maker's file
(MOD_DIR / "gz.mzML.gz").write_bytes(gzip.compress((MOD_DIR / "zl.mzML").read_bytes())); (MOD_DIR / "zl.mzML").unlink()
(MOD_DIR / "q.qgd").write_bytes(shimadzu_sintetico.qgd()[0]); (MOD_DIR / "l.lcd").write_bytes(shimadzu_sintetico.lcd()[0])
MOD_FILES = sorted(MOD_DIR.iterdir())
PAGE_PORT, ENGINE_PORT = 8841, 8842
fails = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e:
        fails.append(name); print("  ", (name, "FAIL " + (str(e) or repr(e))[:600]))
        if os.environ.get("SHIM_DEBUG"): import traceback; traceback.print_exc()
if not (DIST / "index.html").exists() or not all(f.exists() for f in LR_FILES + HR_FILES):
    print("  ", ("dist", "FAIL run tools/build_site.py and crates/mzlab-desktop/prepare.py first")); sys.exit(1)
subprocess.run(["cargo", "build", "-q", "-p", "mzlab-desktop", "--example", "serve"], cwd=ROOT, check=True)
LIBDIR = Path(tempfile.mkdtemp(prefix="mzlab-libs-")) / "Librerie"      # the native folder of the libraries (does not exist yet: the app creates it)
DATA = Path(tempfile.mkdtemp(prefix="mzlab-data-"))                    # the folder of the app: files.json, kv.json, the indexes
eng = subprocess.Popen([str(ROOT / "target" / "debug" / "examples" / "serve"), str(ENGINE_PORT), *map(str, LR_FILES + HR_FILES + WIFF_FILES + [RAW_FILE] + MOD_FILES)], stdout=subprocess.PIPE, text=True, env={**os.environ, "MZLAB_LIBDIR": str(LIBDIR), "MZLAB_APP_DIR": str(DATA)})
picked = {}
for line in eng.stdout:
    if line.startswith("FILE "):
        _, i, name, size = line.split(); picked[name] = {"id": int(i), "name": name, "size": int(size)}
    if line.startswith("READY"): break
LR_PICK = [picked[f.name] for f in LR_FILES]; HR_PICK = [picked[f.name] for f in HR_FILES]; WIFF_PICK = [picked[f.name] for f in WIFF_FILES]; RAW_PICK = [picked[RAW_FILE.name]]; MOD_PICK = [picked[f.name] for f in MOD_FILES]

class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
page = ThreadingHTTPServer(("127.0.0.1", PAGE_PORT), partial(Quiet, directory=str(DIST)))
threading.Thread(target=page.serve_forever, daemon=True).start()
FAKE_TAURI = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", json.dumps(LR_PICK))   # the stand-in for window.__TAURI__
def native(route):                    # mzlab.localhost -> the engine over HTTP (what the window does with the custom protocol)
    u = route.request.url.replace("http://mzlab.localhost", f"http://127.0.0.1:{ENGINE_PORT}")
    try:
        data = route.request.post_data_buffer if route.request.method == "POST" else None
        with urllib.request.urlopen(urllib.request.Request(u, data=data, method=route.request.method)) as r: status, body, ctype = r.status, r.read(), r.headers["Content-Type"]
    except urllib.error.HTTPError as e: status, body, ctype = e.code, e.read(), e.headers["Content-Type"]
    route.fulfill(status=status, body=body, headers={"Content-Type": ctype, "Access-Control-Allow-Origin": "*"})
JSON = """async u => { const r = await fetch(u); return { status: r.status, eng: r.headers.get("X-Engine"), j: await r.json() }; }"""
def json_close(a, b, tol=1e-9, path=""):
    if isinstance(a, dict) and isinstance(b, dict):
        assert a.keys() == b.keys(), f"{path}: keys {sorted(a.keys() ^ b.keys())}"
        for k in a: json_close(a[k], b[k], tol, f"{path}.{k}")
    elif isinstance(a, list) and isinstance(b, list):
        assert len(a) == len(b), f"{path}: length {len(a)} against {len(b)}"
        for i, (x, y) in enumerate(zip(a, b)): json_close(x, y, tol, f"{path}[{i}]")
    elif isinstance(a, (int, float)) and isinstance(b, (int, float)) and not isinstance(a, bool):
        assert abs(a - b) <= tol * max(1.0, abs(a), abs(b)), f"{path}: {a} against {b}"
    else: assert a == b, f"{path}: {a!r} against {b!r}"
ctx_ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36"
try:
    with sync_playwright() as p:
        import os; b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        ctx = b.new_context(user_agent=ctx_ua)
        ctx.add_init_script(FAKE_TAURI)
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), native)
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
        missed = []; pg.on("response", lambda r: missed.append(f"{r.status} {r.url}") if r.status >= 400 and f":{PAGE_PORT}/" in r.url else None)
        pg.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html")
        def boot():
            pg.wait_for_selector("#drop", timeout=120000)
            pg.wait_for_function("window.MZLAB_RUST !== undefined && window.MZLAB_DESKTOP === true", timeout=30000)
            pg.wait_for_timeout(1200); assert not missed, "files the package does not carry (in the window that request takes index.html, #7518, #7557): " + ", ".join(sorted(set(missed)))
        step("the page loads with the desktop shim and the native bridge, and asks for no file the package has not", boot)
        def load():
            pg.click("#drop")                                    # the shim opens the (fake) system dialog and hands the files to upload()
            pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= {len(LR_FILES)}", timeout=120000)
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function(f"E.files.length >= {len(LR_FILES)} && E.pending.length === 0", timeout=120000)
            pg.wait_for_function("window.MZLAB_RUST.stats.rust > 0", timeout=60000)
            assert not pg.evaluate("window.MZLAB_LR_MISS || []"), pg.evaluate("window.MZLAB_LR_MISS")
        step("files picked in the dialog are opened and the TIC is drawn by the native engine", load)
        def native_listing():                                    # a dataset the readers do not know is refused through the whole way: bridge, shim, rpc, readers
            f = WIFF_PICK[1]                                     # the points of a .wiff without their pair: nothing in them says what they are
            r = pg.evaluate("""async f => { const file = new File([], "a.bin", { type: "application/x-mzlab-file;id=" + f.id }); Object.defineProperty(file, "size", { value: f.size });
              try { await window.MZLAB_RUST.nativeSamples([{ name: "a.bin", blob: file }]); return "listed"; } catch (e) { return (e.json && e.json.error_key) || String(e); } }""", f)
            assert r != "listed" and r.startswith("err."), r
        step("natsamples reaches the readers of the native engine and refuses a file they do not know", native_listing)
        ref = {}
        def state_same():
            sess = pg.evaluate(JSON, "api/session")["j"]
            ref["names"] = [it["file"] for it in sess["session"]]
            pg.wait_for_function("fetch('api/notebook').then(r => r.json()).then(n => (n.session || []).length >= %d)" % len(LR_FILES), timeout=30000)      # saved a moment after the last change
            nb = pg.evaluate("JSON.parse(JSON.stringify(E.files.filter(f => !f.gone).map(f => ({ file: f.file, label: f.label, time: f.time, type: f.type, conc: f.conc ?? null, cunit: f.cunit ?? null, rep: f.rep || undefined }))))")      # the samples as the page holds them, in the shape the Python reference knows (the notebook is samples/1)
            ref["py"] = PyRef([str(EX / n.split("#")[0]) for n in dict.fromkeys(ref["names"])], nb)
            py = {"state": ref["py"].get("api/state")["j"], "session": ref["py"].get("api/session")["j"]}
            st = pg.evaluate(JSON, "api/state")["j"]
            # The Python reference lacks maker names and the acquisition mode. Check the native fields before comparing shared metadata.
            for sample in sess["session"]:
                assert isinstance(sample["mode"], str) and sample["mode"], sample
                names = sample["scan_names"]
                assert isinstance(names, list) and all(isinstance(n, str) and n for n in names), sample
                if sample["file"].startswith("MRM-Std-"):
                    assert names == [], sample
            # the engine reads the infusion MSn of a file (`msn`, mzlab-core/src/infusion.rs); the Python reference does not
            nomsn = lambda x: {k: nomsn(v) for k, v in x.items() if k not in ("msn", "scan_names") and not (k == "mode" and "scan_names" in x)} if isinstance(x, dict) else [nomsn(v) for v in x] if isinstance(x, list) else x
            # `hr` (high-resolution flag of a file, `sniff.rs`) is the engine's alone, in every `files` list
            nohr = lambda x: {k: ([{a: b for a, b in f.items() if a != "hr"} if isinstance(f, dict) else f for f in nohr(v)] if k == "files" and isinstance(v, list) else nohr(v)) for k, v in x.items()} if isinstance(x, dict) else [nohr(v) for v in x] if isinstance(x, list) else x
            nofl = lambda x: [{a: b for a, b in f.items() if a != "hr"} if isinstance(f, dict) else f for f in x]
            json_close(nomsn(nofl(st["files"])), py["state"]["files"], path="state.files")
            json_close(nomsn(nohr({k: v for k, v in sess.items() if k not in ("workdir", "commit")})), {k: v for k, v in py["session"].items() if k not in ("workdir", "commit")}, path="session")
        step("api/state and api/session: the JSON of the Python reference", state_same)
        def routes_same():
            names = ref["names"]; k = {n.split("#")[0]: i for i, n in reversed(list(enumerate(names)))}
            full, full2, ms2, mrm = k["FullScan-10min.mzML"], k["FullScan-30min.mzML"], k["MS2-15min.mzML"], k["MRM-Std-2.4ppm.mzML"]
            urls = [f"api/chrom?k={full}&kind=tic&level=1", f"api/chrom?k={full}&kind=bpc&level=1&mz0=150&mz1=400", f"api/xic?k={full},{full2}&mz=364&tol=0.35&level=1",
                    f"api/filters?k={full}", f"api/scanlist?k={full}&level=1", f"api/nearest_scan?k={full}&rt=9&level=1", f"api/scaninfo?k={full}&sid=3",
                    f"api/spectrum?k={full}&rt0=14&rt1=14.7&level=1&bin=0.1", f"api/spectra?k={full}&i0=100&i1=104&level=1&bin=0.1", f"api/scan?k={full}&sid=300",
                    f"api/fileinfo?k={full}", f"api/ms2tr?k={ms2}", f"api/scan_axis?k={full}&level=1", f"api/mrm?k={mrm}", f"api/contaminants",
                    "api/formula?f=C6H12O6", "api/formula?f=Xx2", "api/composition?mz=233.0243&elements=C%3A0-20%2CH%3A0-40%2CN%3A0-5%2CO%3A0-8&tol=5&unit=ppm&max=10",
                    f"api/map?k={full}", f"api/map?k={full2}&bg=1&agg=mean", f"api/map?k={full}&ref={full2}&norm=max", f"api/mapsnap?k={full}&rt=14.25&mz=364.4",
                    f"api/mappunti?k={full}&ref={full2}&pts=14.3,364.3;14.32,194.2",
                    f"api/origin?k={full}&mz=194.2&parent=364.37", f"api/chrom?k={full2}&ref={full}", f"api/xic?k={full2}&ref={full}&mz=364.4&tol=0.35", f"api/mrm?k={mrm}&ref={mrm}",
                    f"api/qaqc?k={full},{full2}&roles=sample,blank&mz=364.4&rt=14.3&ratio=1", "api/method_warnings", f"api/gradient?k={full}", f"api/delay?k={full}", f"api/chrom?k={full}&kind=pda",
                    f"api/chrom?k={mrm}", f"api/chrom?k={mrm}&kind=bpc", f"api/chrom?k={mrm}&kind=srm", f"api/xic?k={mrm}&mz=200&tol=0.35", f"api/filters?k={mrm}", f"api/scanlist?k={mrm}"]
            bad = []
            for u in urls:
                a = pg.evaluate(JSON, u); b2 = ref["py"].get(with_lines(u, a["j"]))
                if a["status"] != b2["status"]: bad.append((u, a["status"], b2["status"], str(a["j"])[:120])); continue
                if a["status"] == 200:
                    for r in (a["j"], b2["j"]):
                        if isinstance(r, dict): r.pop("timing", None)
                    try: json_close(a["j"], b2["j"], 1e-6, u)
                    except AssertionError as e: bad.append(str(e)[:200])
                if a["eng"] != "rust": bad.append((u, "engine", a["eng"]))
            assert not bad, bad[:4]
            POST = """async ([u, b]) => { const r = await fetch(u, { method: "POST", body: JSON.stringify(b) }); return { status: r.status, eng: r.headers.get("X-Engine"), j: await r.json() }; }"""
            pts = [{"file": f"f{i}", "time": t, "rt": 5.0, "area": 100.0 * (i + 1), "height": 9.0 * i} for i, t in enumerate([30, 0, 60, 15])]
            for u, body in [("api/stat/profile", {"points": pts, "metric": "area"}), ("api/gradient_parse", {"fmt": "csv", "text": "0,5\n5,95\n10,95\n11,5"})]:
                a = pg.evaluate(POST, [u, body]); b2 = ref["py"].post(u, body)
                assert a["status"] == b2["status"] == 200 and a["eng"] == "rust", (u, a["status"], b2["status"])
                json_close(a["j"], b2["j"], 1e-9, u)
            assert not pg.evaluate("window.MZLAB_LR_MISS || []"), pg.evaluate("window.MZLAB_LR_MISS")
        step("every route of the low-resolution flow: the JSON of the Python reference, nothing left to Python", routes_same)
        def persists():
            assert (DATA / "files.json").is_file() and (DATA / "kv.json").is_file() and list((DATA / "mzidx").glob("*.mzidx")), list(DATA.rglob("*"))
            pg.wait_for_function("fetch('api/notebook').then(r => r.json()).then(n => (n.session || []).length >= %d)" % len(LR_FILES), timeout=30000)
            pg.reload(); pg.wait_for_function("[...document.querySelectorAll('.pnl canvas')].some(c => c.checkVisibility())", timeout=120000)      # the first canvas may be a hidden one
            pg.wait_for_function("E.files.length >= 1 && window.MZLAB_LR !== undefined", timeout=120000)
            assert sorted(f["name"] for f in pg.evaluate(JSON, "api/state")["j"]["files"]) == sorted(f.name for f in LR_FILES)
        step("the files and the notebook are still there after a reload (the app's folder), as references to the files on the disk", persists)
        def dragged():                                           # a File that only exists in the page (not picked in the dialog): its bytes go to the app once
            pg.set_input_files("#pick", [str(EX / "FullScan-5min.mzML")])
            pg.wait_for_function("fetch('api/state').then(r => r.json()).then(s => s.files.some(f => f.name === 'FullScan-5min.mzML'))", timeout=60000)
            assert (DATA / "files" / "FullScan-5min.mzML").is_file()
            pg.evaluate("fetch('api/remove', { method: 'POST', body: JSON.stringify({ name: 'FullScan-5min.mzML' }) })")
            pg.wait_for_function("fetch('api/state').then(r => r.json()).then(s => !s.files.some(f => f.name === 'FullScan-5min.mzML'))", timeout=30000)
            assert not (DATA / "files" / "FullScan-5min.mzML").exists()
        step("a File of the page (no dialog) is sent to the app as bytes, and removing it removes the copy", dragged)
        def mixed_errors():
            names = ["gone.raw", "gone.dam"]
            failed = [{"id": 0, "name": name, "size": 0, "err": json.dumps({"error_key": "err.file.gone", "params": {"name": name}})} for name in names]
            pg.evaluate("""files => {
                window.__DROPPED = files;
                return window.__DROP({ payload: { paths: files.map(f => "/" + f.name) } });
            }""", failed)
            notice = pg.locator("body").inner_text()
            assert all(name in notice for name in names), "a mixed drop must report both missing files"
        step("a mixed data and method drop keeps both errors visible", mixed_errors)
        def dropped_anywhere():                                  # the webview swallows the HTML drop: a drop on the window after loading (not on the loading screen) still opens the files in the Data view
            pg.evaluate("setView('draw')"); assert pg.evaluate("S.view") == "draw"
            pg.evaluate("window.__SPY = []; const u = window.upload; window.upload = (f, into) => { window.__SPY.push([f.map(x => x.name), into]); return u(f, into); }; window.__DROPPED = %s; window.__DROP({ payload: { paths: ['/dropped/file'] } })" % json.dumps(HR_PICK[:1]))
            pg.wait_for_function("window.__SPY.length === 1", timeout=30000)
            assert pg.evaluate("S.view") == "data" and pg.evaluate("window.__SPY[0][1]") == "data", pg.evaluate("[S.view, window.__SPY]")
            pg.evaluate("window.upload = (f, into) => {}; window.__DROP({ payload: { paths: [] } })")           # an empty drop does nothing
        step("a drop on the window after loading opens the files in the Data view", dropped_anywhere)
        def drag_overlay():                                      # no HTML dragenter in the webview: the native drag events show the same page-wide overlay as the site
            pg.evaluate("setView('draw')")
            # Queue a held move before the lazy script can bind. A file drag can then rest without another drag-over.
            pg.evaluate("""() => {
                window.__LISTEN['tauri://drag-enter']({ payload: { paths: ['/dropped/file'] } });
                dispatchEvent(new PointerEvent('pointermove', { buttons: 1 }));
            }""")
            pg.wait_for_function("() => document.getElementById('drop-all')", timeout=30000)
            assert pg.is_visible("#drop-all"), "a move with the button down must keep the native drag"
            lib.frames(pg, 60)                                   # still there after the 700 ms of a web drag
            assert pg.is_visible("#drop-all") and "Release to" in pg.inner_text("#drop-all")
            pg.evaluate("window.__LISTEN['tauri://drag-over']({ payload: { position: { x: 5, y: 5 } } })")
            assert pg.is_visible("#drop-all")
            pg.evaluate("window.__LISTEN['tauri://drag-leave']({ payload: {} })")
            assert pg.evaluate("document.getElementById('drop-all').hidden")
            pg.evaluate("window.__LISTEN['tauri://drag-enter']({ payload: { paths: ['/dropped/file'] } })")
            pg.mouse.move(40, 40)
            assert pg.evaluate("document.getElementById('drop-all').hidden"), "a pointer move means the drag ended (its drag-leave was missed)"
            pg.evaluate("window.__LISTEN['tauri://drag-enter']({ payload: { paths: ['/dropped/file'] } })")
            pg.evaluate("window.upload = (f, into) => {}; window.__LISTEN['tauri://drag-drop']({ payload: { paths: [] } })")
            assert pg.evaluate("document.getElementById('drop-all').hidden"), "the drop ends the overlay"
        step("a native drag over the window shows the page-wide overlay until drag-leave or the drop", drag_overlay)
        def demo():                                              # «Try example files»: the page fetches the demo mzML from its own bundle and sends them to the app as bytes
            c3 = b.new_context(user_agent=ctx_ua); c3.add_init_script(FAKE_TAURI); c3.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            c3.add_init_script("window.__RECENT = new Promise(done => window.releaseRecent = () => done([{i:0,name:'run.mzML',n:1,kind:'file',opened:1}]))")
            pg3 = c3.new_page(); pg3.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
            pg3.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); pg3.wait_for_function("window.MZLAB_RUST !== undefined && window.MZLAB_DESKTOP === true", timeout=120000)
            pg3.evaluate("fetch('api/new', { method: 'POST', body: JSON.stringify({ fresh: true }) })"); pg3.reload(); pg3.wait_for_selector("#demobtn", timeout=120000)
            pg3.wait_for_function("window.__CALLS?.includes('recent_list') && !!document.querySelector('#demobtn').onclick")
            if pg3.is_visible("#demochoice"): pg3.click("#demobtn")
            pg3.press("#demobtn", "Enter"); pg3.evaluate("releaseRecent()")
            pg3.wait_for_selector("#recent")
            assert pg3.is_visible("#demochoice"), "Late recents closed examples opened by keyboard"
            pg3.click("[data-demo=mrm]")
            pg3.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 4", timeout=120000)
            assert not pg3.evaluate("window.MZLAB_LR_MISS || []")
            c3.close()
            c4 = b.new_context(user_agent=ctx_ua); c4.add_init_script(FAKE_TAURI)         # a webview that drops the body of a POST (WKWebView with a Blob): the message must say the file did not arrive
            def no_body(route):
                if "lr/upload" not in route.request.url: return native(route)
                route.fulfill(status=400, body=json.dumps({"error": "x", "error_key": "err.file.unknown", "params": {"detail": "empty upload"}}), headers={"Content-Type": "application/json", "Access-Control-Allow-Origin": "*"})
            c4.route(re.compile(r"http://mzlab\.localhost/.*"), no_body)
            pg4 = c4.new_page(); pg4.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); pg4.wait_for_function("window.MZLAB_DESKTOP === true", timeout=120000)
            pg4.evaluate("fetch('api/new', { method: 'POST', body: JSON.stringify({ fresh: true }) })"); pg4.reload(); pg4.wait_for_selector("#demobtn", timeout=120000)
            if not pg4.is_visible("#demochoice"): pg4.click("#demobtn")
            pg4.click("[data-demo=mrm]")
            pg4.wait_for_timeout(8000); pg4.wait_for_function("document.body.innerText.includes('did not receive the file')", timeout=60000)
            assert "Thermo" not in pg4.inner_text("body")
            c4.close()
        step("the demo files load in the app (fetched from the bundle, sent as bytes)", demo)
        def hr():
            c2 = b.new_context(user_agent=ctx_ua); c2.add_init_script(FAKE_TAURI + "\nwindow.__PICK = %s;" % json.dumps(HR_PICK)); c2.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            pg2 = c2.new_page(); pg2.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
            pg2.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html?riparti=1"); pg2.wait_for_selector("#drop", timeout=120000)
            pg2.click("#drop"); pg2.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= {len(HR_FILES)}", timeout=120000)
            pg2.click("#opbtn"); pg2.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg2.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000); pg2.wait_for_timeout(1500)
            sess = pg2.evaluate(JSON, "api/session")["j"]
            py = PyRef([str(f) for f in HR_FILES])
            items = sess["session"]
            ms1 = [k for k, it in enumerate(items) if "MS1" in it["label"] or it.get("kind") == "full"]
            ka, kc = ms1[0], ms1[1]
            sid = py.get(f"api/dda?k={ka}")["j"]["sid"]
            urls = [f"api/dda?k={ka}", f"api/spectrum?k={ka}&rt0=0&rt1=1000&level=1", f"api/spectrum?k={ka}&rt0=0&rt1=1000&level=2", f"api/spectra?k={ka}&level=1&i0=0&i1=2", f"api/spectra?k={ka}&level=2&i0=0&i1=3",
                    f"api/scan?k={ka}&sid={sid[5]}", f"api/scanavg?k={ka}&sids=" + ",".join(str(x) for x in sid[3:9]), f"api/map?k={ka}", f"api/map?k={ka}&ref={kc}&norm=max", f"api/mapsnap?k={ka}&rt=14.3&mz=364.07",
                    f"api/mappunti3d?k={ka}&rt0=14&rt1=14.6&mz0=363&mz1=367&max=300", f"api/origin?k={ka}&mz=305.0702&parent=364.0737", f"api/subxic?k={ka}&f=C14H14F4N3O2S&ppm=5&min=150",
                    f"api/fileinfo?k={ka}", f"api/scanlist?k={ka}&level=1", f"api/spectrum?k={ka}&rt0=14.2&rt1=14.6&level=1&bgk=0&bgrt0=10.1&bgrt1=10.9"]
            bad = []
            for u in urls:
                a = pg2.evaluate(JSON, u); b2 = py.get(u)
                if a["status"] != b2["status"]: bad.append((u, a["status"], b2["status"], str(a["j"])[:100])); continue
                if a["status"] == 200:
                    for r in (a["j"], b2["j"]):
                        if isinstance(r, dict): r.pop("timing", None)
                    try: json_close(a["j"], b2["j"], 1e-6, u)
                    except AssertionError as e: bad.append(str(e)[:200])
            assert not bad, bad[:4]
            r = pg2.evaluate("""async u => { const r = await fetch(u); const b = new Uint8Array(await r.arrayBuffer()); return { status: r.status, size: b.length }; }""", f"api/scanbin?k={ka}&level=1&i0=0&i1=3")
            assert r["status"] == 200 and r["size"] > 100, r
            assert not pg2.evaluate("window.MZLAB_LR_MISS || []"), pg2.evaluate("window.MZLAB_LR_MISS")
            c2.close()
        step("high-resolution files: dda, spectra, scans, maps, origin, sub-formulas, the binary block: the Python reference's JSON, nothing left to Python", hr)
        def open_upd():
            # the update arrow lives in the "app" group of the settings panel
            pg.click("#np-set"); pg.wait_for_selector("#uipset"); pg.evaluate("document.getElementById('uip-g-app').open = true")
            pg.wait_for_selector("#uip-upd"); pg.click("#uip-upd")
        def upd_set(check):
            pg.evaluate("c => { window.__UPD.check = c; window.__UPD.calls.length = 0; window.__UPD.progress.length = 0; }", check)
        def gear_check():
            pg.evaluate("document.querySelector('#updbox') && document.querySelector('#updbox').remove()")
            open_upd()
            pg.wait_for_function("document.querySelector('#updbox') && !/…/.test(document.querySelector('#updbox').textContent)", timeout=10000)
            return pg.inner_text("#updbox")
        def t(key, **kw): return pg.evaluate("([k, kw]) => I18N.t(k, kw)", [key, kw])
        def upd_available():
            upd_set({"status": "available", "version": "b", "files": 3, "bytes": 3000000})
            open_upd()     # a check by hand that finds an update downloads it at once: the click on the arrow was the consent
            pg.wait_for_selector("#updbox button[data-a=restart]", timeout=10000)
            assert pg.evaluate("window.__UPD.calls") == ["update_check", "update_apply"]
            assert t("update.ready") in pg.inner_text("#updbox")
            pg.click("#updbox button[data-a=restart]")
            pg.wait_for_function("window.__UPD.restarted === true")
        step("settings: the update arrow downloads what it finds, then 'restart now'", upd_available)
        def upd_uptodate():
            upd_set({"status": "uptodate", "version": "b"})
            assert t("update.uptodate") in gear_check()
        step("settings: up to date", upd_uptodate)
        def upd_offline():
            upd_set({"status": "error", "error_key": "update.error.offline", "detail": "no route"})
            assert t("update.error.offline") in gear_check()
        step("settings: no internet gives a clear message, not an error", upd_offline)
        def upd_newapp():
            upd_set({"status": "newapp", "min": "9.9.9", "url": "https://github.com/mzCommons/mzlab/actions/workflows/desktop.yml"})
            pg.evaluate("window.__SELF = { status: 'error' }"); gear_check(); pg.evaluate("delete window.__SELF")      # a program check that failed does not hide it
            assert "9.9.9" in pg.inner_text("#updbox") and pg.locator("#updbox a").count() == 0      # the notice of the new version installs it
        step("settings: a web part that needs a newer app says so, with no page to visit", upd_newapp)
        def upd_silent():
            pg.evaluate("document.querySelector('#updbox') && document.querySelector('#updbox').remove()")
            upd_set({"status": "uptodate", "version": "b"})
            pg.evaluate("DESKUPD.check(true)"); pg.wait_for_function("window.__UPD.calls.length === 1")
            assert pg.evaluate("document.querySelector('#updbox')") is None
            upd_set({"status": "available", "version": "c", "files": 1, "bytes": 1000, "stages": True})
            pg.evaluate("DESKUPD.check(true)"); pg.wait_for_function("window.__UPD.calls.includes('update_apply')"); pg.wait_for_timeout(200)
            assert pg.evaluate("document.querySelector('#updbox')") is None
        def upd_click_during_silent():          # the manual click while the silent check is in flight is not lost: it shows the same answer as a dialog
            pg.evaluate("document.querySelector('#updbox') && document.querySelector('#updbox').remove()")
            upd_set({"status": "available", "version": "d", "files": 2, "bytes": 2000000})
            pg.evaluate("() => { window.__UPD.delay = 1500; DESKUPD.check(true); }"); pg.wait_for_function("window.__UPD.calls.length === 1")
            open_upd()
            pg.wait_for_selector("#updbox button[data-a=restart]", timeout=10000)
            assert pg.evaluate("window.__UPD.calls") == ["update_check", "update_apply"], pg.evaluate("window.__UPD.calls")    # one check: the click takes it over and downloads what it found
            pg.evaluate("window.__UPD.delay = 0")
        step("settings: a click during the silent check takes it over", upd_click_during_silent)
        step("silent check: no box, the new pages download for the next start", upd_silent)
        # ---- the native folder of the libraries (crates/mzlab-desktop/src/libraries.rs behind lib/*, read by libreria-worker.js with the same code as the browsers)
        def rec(name, prec): return f"Name: {name}\nPrecursorMZ: {prec}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 4\n60.5\t100\n100.1\t400\n150.2\t900\n200.3\t300\n"
        Q = [[60.5, 100], [100.1, 400], [150.2, 900], [200.3, 300]]
        def states(): return pg.evaluate("LIB.call('list').then(r => ({ mode: r.folder.mode, dir: r.folder.name, v: r.voci.map(v => [v.nome, v.tipo, v.stato]) }))")
        def native_empty():
            pg.wait_for_function("window.LIB !== undefined"); s_ = states()
            assert s_["mode"] == "native" and s_["v"] == [] and s_["dir"].endswith("Librerie"), s_
        step("the native folder is empty (it does not even exist yet) and the page knows it is the native one", native_empty)
        def native_index():
            LIBDIR.mkdir(parents=True); (LIBDIR / "a.msp").write_text(rec("Match", 300.1) + "\n" + rec("Lontano", 400.1), encoding="utf-8")
            assert states()["v"] == [["a.msp", "sorgente", "da_indicizzare"]]
            r = pg.evaluate("LIB.call('index', { name: 'a.msp' })"); assert r["info"]["n"] == 2, r
            assert states()["v"] == [["a.msp", "sorgente", "pronta"]]
            assert (LIBDIR / ".mzlab" / "a.msp.mzlib").stat().st_size > 100 and (LIBDIR / ".mzlab" / "a.msp.idx.json").is_file()
            assert not list(LIBDIR.rglob("*.part")), "no partial file stays"
            r = pg.evaluate("LIB.call('search', { peaks: %s, prec: 300.1, pol: 1, tol: { v: 10, unit: 'ppm' }, frag: 0.01 }).then(r => r.results.map(x => x.name))" % json.dumps(Q)); assert r == ["Match"], r
        step("a source of the folder is indexed into `.mzlab/` on the disk and searched (read memory-mapped by the native side)", native_index)
        def native_changed():
            (LIBDIR / "a.msp").write_text(rec("Match", 300.1) + "\n" + rec("Nuovo", 600.1), encoding="utf-8")
            assert states()["v"] == [["a.msp", "sorgente", "da_indicizzare"]]
        step("a changed source is «to index» again", native_changed)
        def native_damaged():
            pg.evaluate("LIB.call('index', { name: 'a.msp' })"); assert states()["v"][0][2] == "pronta"
            idx = LIBDIR / ".mzlab" / "a.msp.mzlib"; idx.write_bytes(idx.read_bytes()[:40]); assert states()["v"][0][2] == "danneggiata"
            pg.evaluate("LIB.call('index', { name: 'a.msp' })"); pg.evaluate("LIB.call('remove', { id: 'f:a.msp' })")
            assert (LIBDIR / "a.msp").is_file() and states()["v"] == [["a.msp", "sorgente", "da_indicizzare"]]
        step("a truncated index is «damaged», indexing again mends it, removing it leaves the source", native_damaged)
        def desktop_dad():
            c4 = b.new_context(user_agent=ctx_ua, viewport={"width": 1400, "height": 900})
            c4.add_init_script("window.__NEWRUN = true; window.__PICK = %s;\n" % json.dumps(WIFF_PICK) + FAKE_TAURI); c4.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            q = c4.new_page(); q.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
            q.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); q.wait_for_selector("#drop", timeout=120000)
            q.wait_for_function("window.MZLAB_RUST !== undefined && window.MZLAB_DESKTOP === true", timeout=30000)
            q.click("#drop"); q.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            q.click("#opbtn"); q.wait_for_function("E.files.length >= 1 && E.pending.length === 0 && E.files[0].pda === true", timeout=120000)
            q.click("#np-map"); q.wait_for_function("E.files[0]._pdaMap === true", timeout=60000)
            q.select_option("body select[data-o=mapKind]", "pda")
            M = "E.panels.find(q=>q.type==='map')"
            q.wait_for_function(f"{M}._a && {M}._a.pda && {M}._a.mat && {M}._a.mat.nmz === 201", timeout=60000)
            UV = "E.panels.find(q=>q.type==='spec'&&q.uv)"
            q.evaluate(f"{M}.cv.scrollIntoView({{block:'center'}})")      # the map may sit below the 900 px fold: a click there lands on nothing
            box = q.evaluate(f"(()=>{{const p={M},b=p.cv.getBoundingClientRect(),a=p._a;return {{x:b.x+a.X(1.0),y:b.y+M.t+(a.H-M.t-M.b)/2}}}})()")
            q.mouse.dblclick(box["x"], box["y"])
            q.wait_for_function(f"!!({UV} && {UV}._a && {UV}._a.uvd)", timeout=60000)
            a = q.evaluate(f"({{n: {UV}._a.uvd.nm.length, mx: {UV}._a.uvd.nm[{UV}._a.uvd.y.indexOf(Math.max(...{UV}._a.uvd.y))]}})")
            assert a["n"] == 201 and abs(a["mx"] - 260) <= 1, a
            q.click("[data-o=kind]"); q.click(".can-pop [role=treeitem][data-kind=pda]")                                  # the channel picker: the PDA row
            q.wait_for_function("E.panels.find(q=>q.type==='chrom')._a && E.panels.find(q=>q.type==='chrom').kind==='pda'", timeout=60000)
            q.evaluate("wlOpen(E.panels.find(q=>q.type==='chrom'), 258, 262, E.files[0].k)")                  # the λ trace: 258-262 nm
            q.wait_for_function("E.panels.some(q=>q.type==='chrom'&&q.kind==='pda'&&q.mz0===258&&q._a)", timeout=60000)
            miss = [m for m in q.evaluate("window.MZLAB_LR_MISS || []") if re.search(r"pda|uvspec|uvxic|kind=pda", m)]        # the routes of the detector are all answered
            assert not miss, miss
            c4.close()
        step("desktop: PDA map, UV spectrum and λ trace of a .wiff with DAD", desktop_dad)
        def raw_again():
            c5 = b.new_context(user_agent=ctx_ua)
            c5.add_init_script("window.__NEWRUN = true; window.__PICK = %s;\n" % json.dumps(RAW_PICK) + FAKE_TAURI); c5.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            q = c5.new_page(); q.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
            q.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); q.wait_for_selector("#drop", timeout=120000)
            q.wait_for_function("window.MZLAB_RUST !== undefined && window.MZLAB_DESKTOP === true && typeof ST !== 'undefined'", timeout=30000)
            # upload() counted: a loading has ended when the count grows; #drop may be hidden behind the list of the files, the shim takes its click
            count = "(() => { if (window.__ups === undefined) { const u = window.upload; window.__ups = 0; window.upload = async (...a) => { try { return await u(...a); } finally { window.__ups++; } }; } return window.__ups; })()"
            idle = "UPBUSY === 0 && OPENNOW.busy() === 0"
            def give():
                n = q.evaluate(count); q.evaluate("document.getElementById('drop').click()"); q.wait_for_function(f"window.__ups > {n} && {idle}", timeout=180000)
            rows = lambda: (q.evaluate("ST.files.map(f => f.name).filter(n => n.startsWith('synt')).sort()"), sorted(x.name for x in DATA.rglob("synt*.mzidx")))
            give(); q.wait_for_function(f"ST.files.some(f => f.name === 'synt.mzML' && OPENNOW.isOpen(f.name)) && {idle}", timeout=180000)
            first = rows(); assert first == (["synt.mzML"], ["synt.mzML.mzidx"]), first
            give(); assert rows() == first, ("the same .raw picked again", first, rows())
            c5.close()
        step("desktop: the same .raw picked again keeps its one row and its one index (natsame)", raw_again)
        import shim_first_window
        step("desktop: a scan of a maker's sample is shown and answers a click before its index exists (natscan)", lambda: shim_first_window.run(p, ROOT, PAGE_PORT, ENGINE_PORT + 1, wr, FAKE_TAURI, ctx_ua))
        def module_types():                  # the site reads these through its readers modules, which need the bytes; the stubs of the app have none, so its native side reads them
            c7 = b.new_context(user_agent=ctx_ua)
            c7.add_init_script("window.__NEWRUN = true; window.__PICK = %s;\n" % json.dumps(MOD_PICK) + FAKE_TAURI); c7.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            q = c7.new_page(); q.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
            q.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); q.wait_for_selector("#drop", timeout=120000)
            q.wait_for_function("window.MZLAB_RUST !== undefined && window.MZLAB_DESKTOP === true && typeof ST !== 'undefined'", timeout=30000)
            want = ["an.mzML", "gz.mzML", "l.mzML", "nc.mzML", "np.mzML", "q.mzML", "wc.mzML", "wm.mzML", "wx.mzML", "xm.mzML"]
            q.evaluate("document.getElementById('drop').click()")
            q.wait_for_function(f"{json.dumps(want)}.every(n => ST.files.some(f => f.name === n && OPENNOW.isOpen(n))) && UPBUSY === 0 && OPENNOW.busy() === 0", timeout=180000)
            got = q.evaluate("ST.files.map(f => [f.name, f.n_spectra || f.scans || 0]).sort()")
            assert [g[0] for g in got] == want and all(g[1] > 0 for g in got), got
            assert not q.evaluate("CONV.files.size"), "nothing went to a readers module of the page"
            c7.close()
        step("desktop: Numpress mzML, mzXML, .mzML.gz, .cdf, .nc, .qgd, .lcd and an open format called .raw open as the native side reads them (no module of the page, no bytes in the page)", module_types)
        def d_again():
            c6 = b.new_context(user_agent=ctx_ua)
            c6.add_init_script("window.__NEWRUN = true;\n" + FAKE_TAURI); c6.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            q = c6.new_page(); q.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
            q.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); q.wait_for_selector("#drop", timeout=120000)
            q.wait_for_function("window.MZLAB_RUST !== undefined && window.MZLAB_DESKTOP === true && typeof ST !== 'undefined'", timeout=30000)
            count = "(() => { if (window.__ups === undefined) { const u = window.upload; window.__ups = 0; window.upload = async (...a) => { try { return await u(...a); } finally { window.__ups++; } }; } return window.__ups; })()"
            idle = "UPBUSY === 0 && OPENNOW.busy() === 0"
            def give():      # «Load a folder»: the webview gives Files, the shim sends their bytes (lr/upload)
                n = q.evaluate(count); q.set_input_files("#pickdir", str(D_DIR)); q.wait_for_function(f"window.__ups > {n} && {idle}", timeout=180000)
            own = lambda: sorted((p.name, p.stat().st_mtime_ns) for p in DATA.rglob("files/*MSScan.bin"))
            rows = lambda: (q.evaluate("ST.files.map(f => f.name).filter(n => /^(uno|due)/.test(n)).sort()"), sorted(x.name for x in DATA.rglob("*.mzidx") if re.match(r"(uno|due)", x.name)))
            give(); q.wait_for_function(f"['uno.mzML', 'due.mzML'].every(n => ST.files.some(f => f.name === n && OPENNOW.isOpen(n))) && {idle}", timeout=180000)
            first, kept = rows(), own()
            assert first == (["due.mzML", "uno.mzML"], ["due.mzML.mzidx", "uno.mzML.mzidx"]), first
            assert len(kept) == 2, ("each .D keeps its own members", kept)
            give(); assert rows() == first, ("the same .D folders picked again", first, rows())
            assert own() == kept, ("the members are not sent again", kept, own())
            c6.close()
        step("desktop: the same .D folders picked again keep their rows, indexes and members (natsame, lr/upload)", d_again)
        def cold_start():
            c3 = b.new_context(user_agent=ctx_ua); c3.add_init_script("window.__NEWRUN = true;\n" + FAKE_TAURI); c3.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            q = c3.new_page(); q.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
            url = f"http://127.0.0.1:{PAGE_PORT}/index.html"
            running = "window.qqReady === true && sessionStorage.getItem('mzlab.run') === '1' && !window.__before"
            def state(): return q.evaluate("""async () => { const o = []; for await (const [n] of (await navigator.storage.getDirectory()).entries()) o.push(n);
                return { opfs: o, files: E.files.length, ls: Object.keys(localStorage).filter(k => /^(qqq|mzlab)/i.test(k)) } }""")
            q.goto(url); q.wait_for_function(running, timeout=120000)               # the first page of a new run
            q.wait_for_selector("#drop", timeout=120000); q.click("#drop")
            q.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= {len(LR_FILES)}", timeout=120000)
            q.evaluate("""async () => { await (await navigator.storage.getDirectory()).getDirectoryHandle('invented-work', { create: true });
                localStorage.setItem('mzlab.map', '{"pal":"cividis"}'); localStorage.setItem('mzlab.prefs', '{"theme":"dark"}'); localStorage.setItem('mzlab.bar.side', 'l') }""")
            q.click("#opbtn"); q.wait_for_function(f"E.files.length >= {len(LR_FILES)}", timeout=120000)
            q.evaluate("window.__before = 1"); q.reload(); q.wait_for_function(running, timeout=120000)
            s = state(); assert "invented-work" in s["opfs"] and "mzlab.map" in s["ls"] and "mzlab.bar.side" in s["ls"], s            # a reload in the same run keeps the work
            q.evaluate("window.__before = 1; sessionStorage.clear()"); q.reload(); q.wait_for_function(running, timeout=120000)       # the app was closed and opened again
            s = state()
            assert s["files"] == 0 and "invented-work" not in s["opfs"], s
            assert "mzlab.map" not in s["ls"] and q.evaluate("localStorage.getItem('mzlab.bar.side')") != "l", s["ls"]        # the page writes its own defaults again
            assert q.evaluate("localStorage.getItem('mzlab.prefs')") == '{"theme":"dark"}', "settings stay"
            # the indexes of the mzML of the closed run are kept (kept.rs): the same files picked again take them back, nothing is built; `lr_kept` reads and empties the folder (no settings row: the cap and the full reset keep it small)
            held = lambda: sorted(x.name for x in (DATA / "mzidx-kept").glob("*.mzidx")); mine = sorted(f.name + ".mzidx" for f in LR_FILES)
            assert [n for n in mine if n in held()] == mine, ("the cold start keeps the indexes", held()); inodes = sorted((DATA / "mzidx-kept" / n).stat().st_ino for n in mine)
            q.click("#drop"); q.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= {len(LR_FILES)}", timeout=120000)
            assert not [n for n in mine if n in held()] and sorted((DATA / "mzidx" / n).stat().st_ino for n in mine) == inodes, ("the very files of the closed run: nothing was built", held())
            kept = lambda clear: q.evaluate("c => MZLAB_RUST.rpc({ op: 'lr_kept', clear: c }).then(r => JSON.parse(r.info))", clear)
            assert kept(False)["cap"] == 4 << 30
            assert kept(True)["n"] == 0 and not held(), ("lr_kept with clear empties the folder", held())
            c3.close()
        step("a new run of the app starts clean (files, session, working choices); a reload of the same run keeps them; settings stay", cold_start)
        def files_reset():
            # «Files» in the app: the same run (no cold start after its reload), and the native store is cleared by the new page (?riparti=file) as the dialog
            # says: the files go, the drawing in kv.json and the lists of the page stay
            c5 = b.new_context(user_agent=ctx_ua); c5.add_init_script("window.__NEWRUN = true;\n" + FAKE_TAURI); c5.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            q = c5.new_page(); q.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
            running = "window.qqReady === true && sessionStorage.getItem('mzlab.run') === '1' && !window.__before"
            q.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); q.wait_for_function(running, timeout=120000)
            q.wait_for_selector("#drop", timeout=120000); q.click("#drop")
            q.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= {len(LR_FILES)}", timeout=120000)
            q.click("#opbtn"); q.wait_for_function(f"E.files.length >= {len(LR_FILES)}", timeout=120000)
            q.evaluate("""async () => { NB.ket = 'CCO'; await nbSave(true);
                const { DB_NAME, DB_VER, upgrade } = await import(new URL('static/qqq-db.js', location.href).href);      // as the lists code opens it
                const db = await new Promise((ok, no) => { const r = indexedDB.open(DB_NAME, DB_VER); r.onupgradeneeded = () => upgrade(r.result); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
                await new Promise((ok, no) => { const t = db.transaction('user_lists', 'readwrite'); t.objectStore('user_lists').put({ id: 'app-list', name: 'my list' }); t.oncomplete = ok; t.onerror = () => no(t.error); }); db.close(); }""")
            urls = []; q.on("framenavigated", lambda f: urls.append(f.url) if f == q.main_frame else None)
            q.evaluate("window.__before = 1; void QQRESET.run('files')")
            q.wait_for_function(running + " && E.files.length === 0 && !location.search.includes('riparti')", timeout=120000)
            assert [u for u in urls if "riparti=" in u] and all("riparti=file" in u for u in urls if "riparti=" in u), ("the new page finishes «Files», no cold start", urls)
            assert q.evaluate(JSON, "api/state")["j"]["files"] == [], "the native store lists no file"
            got = q.evaluate("""async () => { const db = await new Promise(ok => { const r = indexedDB.open(NOMI.DB); r.onsuccess = () => ok(r.result); });
                const l = await new Promise(ok => { const g = db.transaction('user_lists').objectStore('user_lists').get('app-list'); g.onsuccess = () => ok(!!g.result); }); db.close();
                const nb = JSON.parse(await (await fetch('api/notebook')).text() || '{}') || {}; return { list: l, ket: nb.ket || null, session: (nb.session || []).length }; }""")
            assert got == {"list": True, "ket": "CCO", "session": 0}, ("the drawing and the list stay, the open-files list goes", got)
            c5.close()
        step("«Files» in the app: the native files go, the drawing and the lists stay, and the reload is not a new run", files_reset)
        def store_damaged():
            # a kv.json that is not JSON (synthetic `{`): the app sets it aside as kv.json.bad and the page tells the user once, in the message area, with both names; the next save works
            d2 = Path(tempfile.mkdtemp(prefix="mzlab-bad-")); (d2 / "kv.json").write_text("{")
            e2 = subprocess.Popen([str(ROOT / "target" / "debug" / "examples" / "serve"), str(ENGINE_PORT + 1)], stdout=subprocess.PIPE, text=True, env={**os.environ, "MZLAB_LIBDIR": str(LIBDIR), "MZLAB_APP_DIR": str(d2)})
            try:
                for line in e2.stdout:
                    if line.startswith("READY"): break
                def native2(route):
                    u = route.request.url.replace("http://mzlab.localhost", f"http://127.0.0.1:{ENGINE_PORT + 1}")
                    try:
                        data = route.request.post_data_buffer if route.request.method == "POST" else None
                        with urllib.request.urlopen(urllib.request.Request(u, data=data, method=route.request.method)) as r: status, body, ctype = r.status, r.read(), r.headers["Content-Type"]
                    except urllib.error.HTTPError as e: status, body, ctype = e.code, e.read(), e.headers["Content-Type"]
                    route.fulfill(status=status, body=body, headers={"Content-Type": ctype, "Access-Control-Allow-Origin": "*"})
                c8 = b.new_context(user_agent=ctx_ua); c8.add_init_script("window.__NEWRUN = true;\n" + FAKE_TAURI); c8.route(re.compile(r"http://mzlab\.localhost/.*"), native2)
                q = c8.new_page(); q.on("pageerror", lambda e: fails.append("pageerror " + str(e)[:200]))
                q.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); q.wait_for_function("window.qqReady === true && sessionStorage.getItem('mzlab.run') === '1'", timeout=120000)
                q.wait_for_selector("#drop", timeout=120000); q.evaluate("nbEnsure()")      # the page has read its notebook
                q.evaluate("async () => { NB.ket = 'CCO'; await nbSave(true); }")
                q.wait_for_function("(document.getElementById('rust-note') || {}).hidden === false", timeout=20000)
                text = q.evaluate("document.getElementById('rust-note').textContent")
                assert "kv.json" in text and "kv.json.bad" in text and "set aside" in text, text
                assert (d2 / "kv.json.bad").read_text() == "{", "the damaged file is kept as it was"
                q.evaluate("document.getElementById('rust-note').hidden = true")
                q.evaluate("async () => { NB.ket = 'CCC'; await nbSave(true); }"); time.sleep(1)
                assert q.evaluate("document.getElementById('rust-note').hidden") is True, "told once: the second save is silent"
                assert json.loads((d2 / "kv.json").read_text()) and (d2 / "kv.json.bad").read_text() == "{", "the next save writes a new file; the copy stays"
                c8.close()
            finally:
                e2.kill(); shutil.rmtree(d2, ignore_errors=True)
        step("a damaged kv.json in the app: the message area names it and its copy once; the next save works", store_damaged)
        b.close()
finally:
    eng.kill(); page.shutdown(); shutil.rmtree(RAW_DIR, ignore_errors=True); shutil.rmtree(D_DIR.parent, ignore_errors=True); shutil.rmtree(MOD_DIR, ignore_errors=True)
print("  ", ("result", "FAIL " + ", ".join(fails) if fails else "ok"))
sys.exit(1 if fails else 0)
