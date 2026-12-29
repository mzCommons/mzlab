"""«Install and relaunch» after an update of the pages: the app restarts and the session comes back with no other click (mzlab/web/update-restart.js, shim/session-last.js), in Chromium without Tauri,
against the native engine: two files, an integration and a note written just before the restart. Example files only. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_restart.py"""
import json, os, re, subprocess, sys, tempfile, threading, urllib.error, urllib.request
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import lib  # noqa: F401,E402  (its wait_for_function polls: the page CSP forbids eval)
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
FILES = [ROOT / "mzlab" / "web" / "esempi" / n for n in ("FullScan-10min.mzML", "FullScan-30min.mzML")]
ENGINE_PORT = lib.free_port()
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + (str(e) or repr(e))[:900]))
if not (DIST / "index.html").exists():
    print("  ", ("dist", "FAIL run tools/build_site.py and crates/mzlab-desktop/prepare.py first")); sys.exit(1)
subprocess.run(["cargo", "build", "-q", "-p", "mzlab-desktop", "--example", "serve"], cwd=ROOT, check=True)
DATA = Path(tempfile.mkdtemp(prefix="mzlab-restart-"))
eng = subprocess.Popen([str(ROOT / "target" / "debug" / "examples" / "serve"), str(ENGINE_PORT), *map(str, FILES)], stdout=subprocess.PIPE, text=True, env={**os.environ, "MZLAB_APP_DIR": str(DATA)})
pick = []
for line in eng.stdout:
    if line.startswith("FILE "): _, i, name, size = line.split(); pick.append({"id": int(i), "name": name, "size": int(size)})
    if line.startswith("READY"): break
class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
page = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(DIST)))
PAGE_PORT = page.server_address[1]
threading.Thread(target=page.serve_forever, daemon=True).start()
def native(route):
    u = route.request.url.replace("http://mzlab.localhost", f"http://127.0.0.1:{ENGINE_PORT}")
    try:
        data = route.request.post_data_buffer if route.request.method == "POST" else None
        with urllib.request.urlopen(urllib.request.Request(u, data=data, method=route.request.method)) as r: status, body, ctype = r.status, r.read(), r.headers["Content-Type"]
    except urllib.error.HTTPError as e: status, body, ctype = e.code, e.read(), e.headers["Content-Type"]
    route.fulfill(status=status, body=body, headers={"Content-Type": ctype, "Access-Control-Allow-Origin": "*"})
FAKE = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", json.dumps(pick))
RUNNING = "window.qqReady === true && sessionStorage.getItem('mzlab.run') === '1' && !window.__before"
OPEN = f"E.files.length === {len(FILES)} && E.panels.length > 0"
WORK = """() => { const c = E.panels.find(p => p.type === 'chrom'); return [c.note, c.ints.map(i => [i.id, i.k, i.key]), E.files.map(f => [f.file, f.label]), localStorage.getItem('mzlab.map')]; }"""
UPDATE = """window.__restarted = 0; { const inv = window.__TAURI__.core.invoke, say = { update_check: { status: 'available', files: 1, bytes: 10 }, update_apply: { status: 'ready' }, selfupdate_check: { status: 'none' }, selfupdate_busy: { total: 0 } };
  window.__TAURI__.core.invoke = async (c, a) => { if (c === 'update_restart') { window.__restarted = 1; return null; } return say[c] ? JSON.stringify(say[c]) : inv(c, a); }; } 0"""
MARK = "localStorage.getItem('mzlab.upd.reopen')"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
        ctx.add_init_script("window.__NEWRUN = true; window.__SESSION = { n: 2, missing: [], work: true };\n" + FAKE)
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), native)
        pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
        def new_run(state): pg.evaluate("window.__before = 1; sessionStorage.clear()"); pg.reload(); pg.wait_for_function(f"{RUNNING} && {state}", timeout=120000)
        def updated():
            pg.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); pg.wait_for_function(RUNNING, timeout=120000)
            pg.wait_for_selector("#drop", timeout=120000); pg.click("#drop"); pg.wait_for_function(f"E.files.length === {len(FILES)} && OPENNOW.busy() === 0", timeout=120000)
            pg.evaluate("() => { E.files.forEach(f => { f.vis = true; }); ensureLayout(); redrawAll(); }"); pg.wait_for_function(OPEN, timeout=60000); pg.evaluate(UPDATE)
            pg.evaluate("""() => { const c = E.panels.find(p => p.type === 'chrom'); c.note = 'just before the restart'; E.files[1].label = 'renamed';
              c.ints = [{ id: 900, k: 0, key: 'c|0|tic', a: 1, b: 2, ion: 'tic', file: E.files[0].label }]; DESKUPD.check(false); }""")
            pg.click("#updbox [data-a=restart]")
            pg.wait_for_function("window.__restarted === 1", timeout=60000); want = pg.evaluate(WORK); assert want[0] == "just before the restart" and want[1], want
            new_run(OPEN); assert pg.evaluate(WORK) == want, (pg.evaluate(WORK), want)
            assert pg.evaluate(MARK) is None, "the mark serves once"
        step("after the click on «Install and relaunch» the app restarts and files, integration, note and names are back with no click", updated)
        def plain():
            new_run("E.files.length === 0"); pg.wait_for_selector("#last-session button", timeout=30000)
            pg.evaluate("localStorage.setItem('mzlab.upd.reopen', JSON.stringify({ at: Date.now() - 36e5, what: 'files', hash: '' }))")
            new_run("E.files.length === 0"); pg.wait_for_function(f"{MARK} === null", timeout=30000); pg.wait_for_selector("#last-session button", timeout=30000)
            assert pg.evaluate("E.files.length") == 0, "an old mark reopens nothing"
        step("any other start is empty, with the button; an old mark is dropped", plain)
        b.close()
finally:
    eng.kill(); page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
