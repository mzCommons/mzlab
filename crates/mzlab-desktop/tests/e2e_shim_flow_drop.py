"""A saved Flow result (`.flowpkg`) dropped on the window of the app opens in the Flow page, as on the site; the files dropped with it go to Data. A spectral library goes to the Libraries and a sequence file to its window. In Chromium without Tauri: the page of
the desktop (dist/), the shim, and the engine over HTTP (example `serve`), which reads the dropped files from the disk. This page has no .wasm of Flow: what is checked is that the Flow page gets the whole file, the same one its button gives it.
Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_flow_drop.py"""
import base64, json, os, re, subprocess, sys, tempfile, threading, urllib.error, urllib.request
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import lib  # noqa: E402
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + (str(e) or repr(e))[:900]))
if not (DIST / "index.html").exists():
    print("  ", ("dist", "FAIL run tools/build_site.py and crates/mzlab-desktop/prepare.py first")); sys.exit(1)

tmp = Path(tempfile.mkdtemp(prefix="mzlab-flow-drop-"))
good, gone, mol, data = tmp / "run.flowpkg", tmp / "gone.flowpkg", tmp / "drawn.mol", ROOT / "mzlab" / "web" / "esempi" / "HRMS-0min.mzML"
good.write_bytes(bytes(range(256)) * 300); gone.write_bytes(b"x")
mol.write_text("\n  t\n\n  1  0  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 O   0  0\nM  END\n")
library, notes, sequence = tmp / "invented.msp", tmp / "notes.txt", ROOT / "crates" / "mzlab-cli" / "tests" / "data" / "sequence" / "synthetic-v66.sld"
library.write_text("Name: Invented one\nPrecursorMZ: 222.2222\nPrecursor_type: [M+H]+\nIon_mode: Positive\nNum Peaks: 4\n60.5\t100\n100.1\t400\n150.2\t900\n200.3\t300\n\n")
notes.write_text("a shopping list\n")
subprocess.run(["cargo", "build", "-q", "-p", "mzlab-desktop", "--example", "serve"], cwd=ROOT, check=True)
ENGINE, PAGE = lib.free_port(), lib.free_port()
eng = subprocess.Popen([str(ROOT / "target" / "debug" / "examples" / "serve"), str(ENGINE), *map(str, (good, gone, mol, data, library, notes, sequence))], stdout=subprocess.PIPE, text=True,
                       env={**os.environ, "MZLAB_LIBDIR": str(tmp / "libs"), "MZLAB_DATA": str(tmp / "data")})
picked = {}
for line in eng.stdout:
    if line.startswith("FILE "):
        _, i, name, size = line.split(); picked[name] = {"id": int(i), "name": name, "size": int(size)}
    if line.startswith("READY"): break
gone.unlink()                                                     # it was there when it was dropped
class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
page = ThreadingHTTPServer(("127.0.0.1", PAGE), partial(Quiet, directory=str(DIST)))
threading.Thread(target=page.serve_forever, daemon=True).start()
def native(route):
    q = route.request
    try:
        with urllib.request.urlopen(urllib.request.Request(q.url.replace("http://mzlab.localhost", f"http://127.0.0.1:{ENGINE}"), data=q.post_data_buffer if q.method == "POST" else None, method=q.method)) as r:
            status, body, ctype = r.status, r.read(), r.headers["Content-Type"]
    except urllib.error.HTTPError as e: status, body, ctype = e.code, e.read(), e.headers["Content-Type"]
    route.fulfill(status=status, body=body, headers={"Content-Type": ctype, "Access-Control-Allow-Origin": "*"})
FAKE = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", "[]")
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        def window(held=None):
            ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36", viewport={"width": 1280, "height": 800})
            ctx.add_init_script(FAKE); ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}))}catch(_){}")
            ctx.route(re.compile(r"http://mzlab\.localhost/.*"), native)
            pg = ctx.new_page(); pg.set_default_timeout(60000); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
            pg.add_init_script("""document.addEventListener('flowpkg', async e => { const b = new Uint8Array(await e.detail.arrayBuffer()); let s = ''; for (const x of b) s += String.fromCharCode(x); window.__GOT = [e.detail.name, btoa(s)]; })""")
            if held is not None:
                pg.route(re.compile(r"/static/shell\.js(?:\?.*)?$"), lambda r: held.append(r))
                pg.goto(f"http://127.0.0.1:{PAGE}/index.html", wait_until="commit")
                return pg
            pg.goto(f"http://127.0.0.1:{PAGE}/index.html")
            pg.wait_for_function("window.MZLAB_RUST !== undefined && !!window.__DROP && !!document.getElementById('v-flow')")
            return pg
        def mixed_errors():
            pg = window()
            try:
                pg.wait_for_function("window.AVVIO.stato === 'ready'")
                names = ["gone.raw", "gone.dam"]
                failed = [{"id": 0, "name": name, "size": 0, "err": json.dumps({"error_key": "err.file.gone", "params": {"name": name}})} for name in names]
                pg.evaluate("""files => {
                    window.__DROPPED = files;
                    return window.__DROP({ payload: { paths: files.map(f => "/" + f.name) } });
                }""", failed)
                notice = pg.locator("body").inner_text()
                assert all(name in notice for name in names), "a mixed drop must report both missing files"
            finally:
                pg.context.close()
        step("a mixed data and method drop keeps both errors visible", mixed_errors)
        def early_drop():
            held = []
            early = window(held)
            try:
                early.wait_for_selector("#drop", timeout=60000)
                early.wait_for_function("window.scriptsListed && window.__DROP && [...document.scripts].some(s => s.src.includes('/shell.js'))")
                assert early.evaluate("typeof window.upload") == "undefined"
                early.evaluate("""async () => {
                    await import('./static/own-files.js');
                    window.received = [];
                    window.scriptsListed.then(() => {
                        window.upload = (files, into) => received.push([files.map(f => f.name), into]);
                    });
                    window.dropOne = name => {
                        window.__DROPPED = [{id: 1, name, size: 12}];
                        return window.__DROP({payload: {paths: ['/test/' + name]}});
                    };
                    window.firstDrop = dropOne('early.mzML');
                }""")
                held.pop().continue_()
                early.evaluate("window.firstDrop")
                early.wait_for_function("window.AVVIO.stato === 'ready'", timeout=60000)
                early.evaluate("dropOne('later.mzML')")
                received = early.evaluate("received")
                assert received == [[["early.mzML"], "data"], [["later.mzML"], "data"]], received
            finally:
                early.context.close()
        step("desktop drops before and after the shell loads reach upload once each", early_drop)
        def drop(pg, *names):
            pg.evaluate("f => { window.__DROPPED = f; return window.__DROP({ payload: { paths: f.map(x => '/dropped/' + x.name) } }); }", [picked[n] for n in names])
        def given(pg):
            """The file the Flow page was given, its view, and what it says of it (these bytes are no package)."""
            pg.wait_for_function("!!window.__GOT"); name, body = pg.evaluate("window.__GOT")
            assert name == "run.flowpkg" and base64.b64decode(body) == good.read_bytes(), (name, len(body))
            pg.wait_for_function("(document.getElementById('flow-review') || {}).innerText?.includes('could not be opened')")
            assert pg.evaluate("S.view") == "flow"
            return pg.inner_text("#flow-review")
        def alone():
            pg = window(); drop(pg, "run.flowpkg"); said = given(pg)
            assert pg.evaluate("fetch('api/state').then(r => r.json()).then(s => s.files.length)") == 0, "the result is no data file"
            pg.context.close()
            pg = window(); pg.evaluate("setView('flow')"); pg.set_input_files("#flow-open-file", str(good))
            pg.wait_for_function("(document.getElementById('flow-review') || {}).innerText?.includes('could not be opened')")
            assert pg.inner_text("#flow-review") == said, "the drop and the button say the same"
            pg.context.close()
        step("dropped alone, the result goes to the Flow page as from its button", alone)
        def together():
            pg = window(); drop(pg, data.name, "run.flowpkg"); given(pg)
            pg.wait_for_function("fetch('api/state').then(r => r.json()).then(s => s.files.length === 1 && s.files[0].name === '%s')" % data.name)
            pg.context.close()
        step("dropped with a data file, the result goes to the Flow page and the file to Data", together)
        def recent():
            pg = window(); pg.evaluate("f => window.__LISTEN['recent-opened']({ payload: [f] })", picked["run.flowpkg"]); given(pg); pg.context.close()
        step("opened again from the Recent list, it goes to the Flow page too", recent)
        def structure():
            pg = window(); pg.evaluate("setView('draw')"); pg.wait_for_function("!!window.TPDraw")
            pg.evaluate("() => { TPDraw.files = async files => { window.__MOL = [files[0].name, await files[0].text()]; }; }"); drop(pg, "drawn.mol")
            pg.wait_for_function("!!window.__MOL"); assert pg.evaluate("window.__MOL") == ["drawn.mol", mol.read_text()]
            assert pg.evaluate("S.view") == "draw", "the page stays on Draw"
            pg.context.close()
        step("a structure file dropped on the Draw page goes to the drawing", structure)
        def uploads(pg): pg.evaluate("() => { window.__UP = []; const up = window.upload; window.upload = (f, k) => { __UP.push(...f.map(x => x.name)); return up(f, k); }; }")
        def libraries():
            pg = window(); pg.evaluate("setView('flow')"); uploads(pg)
            drop(pg, library.name)
            pg.wait_for_function("LIB.call('list').then(r => JSON.stringify(r.libs).includes('invented'))")
            assert pg.evaluate("S.view") == "flow" and pg.evaluate("window.__UP") == [], "a library is no data file: the page stays where it is"
            drop(pg, data.name, library.name, notes.name)
            pg.wait_for_function("window.__UP.length > 0 && S.view === 'data'")
            assert sorted(pg.evaluate("window.__UP")) == sorted([data.name, notes.name]), "a text that is no library is told by the data list"
            pg.wait_for_function("fetch('api/state').then(r => r.json()).then(s => s.files.length === 1 && s.files[0].name === '%s')" % data.name)
            pg.context.close()
        step("a spectral library goes to the Libraries, alone or with a data file", libraries)
        def sequences():
            pg = window(); uploads(pg); drop(pg, sequence.name)
            # the engine of the test keeps the files of the steps before: with a run open the table takes the sequence, with none a notice says to load them
            pg.wait_for_function("window.ORDER && (document.body.innerText.includes('Sequence kept') || !!document.querySelector('#flist td[data-ord]'))")
            assert pg.evaluate("window.__UP") == [] and pg.locator("#bigdlg[open]").count() == 0, "a sequence is no data file and opens no window"
            pg.context.close()
            pg = window(); uploads(pg); drop(pg, sequence.name, data.name)
            pg.wait_for_function("window.__UP.length > 0 && window.SEQUENCES.held.size > 0")
            assert pg.evaluate("window.__UP") == [data.name] and pg.locator("#bigdlg[open]").count() == 0, "with a run the sequence opens no window"
            pg.context.close()
        step("a sequence file is kept for the Order column, alone or with a run", sequences)
        def missing():
            pg = window(); pg.evaluate("() => { window.upload = files => { window.__UP = files.map(f => [f.name, f.mzlabZipError]); }; }"); drop(pg, "gone.flowpkg")
            pg.wait_for_function("!!window.__UP"); name, why = pg.evaluate("window.__UP[0]")
            assert name == "gone.flowpkg" and json.loads(why)["error_key"].startswith("err."), why
            pg.context.close()
        step("a result that is gone from the disk is told as an error", missing)
        b.close()
finally:
    eng.terminate(); page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
