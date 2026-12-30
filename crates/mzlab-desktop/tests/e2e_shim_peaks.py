"""Peak measures, export ZIP and saved MSn graphs in the page of the app, which carries no site .wasm (APP-ENGINE-WASM-GAP): in Chromium without Tauri,
the page of dist/ (prepare.py) against the real native engine (`cargo run --example serve`). QUALITA (labels, quality, detection, area, noise) answers through
rpc op `peaks`, the export packs and unpacks through the `zip`/`unzip` routes, a graph without its view goes to op `msncomplete`; the page never starts
peaks-worker.js nor loads a site module for them, and it never sends the engine an operation it has not (#7642). Invented trace. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_peaks.py"""
import json, os, re, subprocess, sys, tempfile, threading, urllib.error, urllib.request
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import lib  # noqa: F401,E402  (its wait_for_function polls: the page CSP forbids eval)
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
ENGINE_PORT = lib.free_port()
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + (str(e) or repr(e))[:900]))
if not (DIST / "index.html").exists():
    print("  ", ("dist", "FAIL run tools/build_site.py and crates/mzlab-desktop/prepare.py first")); sys.exit(1)

subprocess.run(["cargo", "build", "-q", "-p", "mzlab-desktop", "--example", "serve"], cwd=ROOT, check=True)
DATA = Path(tempfile.mkdtemp(prefix="mzlab-peaks-"))
eng = subprocess.Popen([str(ROOT / "target" / "debug" / "examples" / "serve"), str(ENGINE_PORT)], stdout=subprocess.PIPE, text=True, env={**os.environ, "MZLAB_APP_DIR": str(DATA), "MZLAB_LIBDIR": str(DATA / "Librerie")})
for line in eng.stdout:
    if line.startswith("READY"): break
class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
page = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(DIST)))
PAGE_PORT = page.server_address[1]
threading.Thread(target=page.serve_forever, daemon=True).start()
FAKE = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", "[]")
asked = []                                   # every request of the page, to prove which paths it took
refused = []                                 # the operations the engine said it has not: the page must send none of them (#7642)
def native(route):                           # mzlab.localhost -> the engine over HTTP (what the window does with the custom protocol)
    u = route.request.url.replace("http://mzlab.localhost", f"http://127.0.0.1:{ENGINE_PORT}")
    data = route.request.post_data_buffer if route.request.method == "POST" else None
    try:
        with urllib.request.urlopen(urllib.request.Request(u, data=data, method=route.request.method)) as r: status, body, ctype = r.status, r.read(), r.headers["Content-Type"]
    except urllib.error.HTTPError as e: status, body, ctype = e.code, e.read(), e.headers["Content-Type"] or "text/plain"
    if b"unknown operation" in body: refused.append(body.decode("utf-8", "replace")[:120] + " <- " + (route.request.post_data or "")[:80])
    route.fulfill(status=status, body=body, headers={"Content-Type": ctype, "Access-Control-Allow-Origin": "*"})
# Two invented Gaussian peaks (0.6 and 1.3 min) on a small baseline, 200 points.
TRACE = "const x = Array.from({ length: 200 }, (_, i) => i * 0.01), g = (t, c, h) => h * Math.exp(-((t - c) ** 2) / (2 * 0.03 ** 2)), y = x.map(t => 50 + g(t, 0.6, 4000) + g(t, 1.3, 1500) + ((t * 977) | 0) % 7);"
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
        ctx.add_init_script(FAKE)
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), native)
        pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
        pg.on("request", lambda r: asked.append(r.url))
        pg.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html")
        pg.wait_for_function("window.MZLAB_DESKTOP === true && !!window.QUALITA", timeout=120000)

        def measures():
            r = pg.evaluate("async () => { " + TRACE + """ const Q = window.QUALITA;
                return { labels: await Q.labels(x, y, 5, 0.05, 3, false), quality: await Q.quality(x, y, 45, 75), detect: await Q.detect(x, y, 0),
                         area: await Q.peakArea(x, y, 0.5, 0.7, 1, null), noise: await Q.noiseFloor(x, y, 0.5, 0.7, null), on: await Q.available() }; }""")
            assert r["on"], "QUALITA says the engine cannot answer"
            assert r["labels"] and abs(r["labels"][0]["rt"] - 0.6) < 0.02, r["labels"]
            assert r["quality"] and r["quality"]["gaussian"] > 0.9, r["quality"]
            assert r["detect"] and len(r["detect"]) >= 2, r["detect"]
            assert json.loads(r["area"])["area"] > 0, r["area"]
            assert isinstance(r["noise"], str) and r["noise"], r["noise"]
            assert any("mzlab.localhost/rpc" in u for u in asked)
            assert not [u for u in asked if "peaks-worker.js" in u], "the app started the .wasm worker of the site"
        step("QUALITA answers through the native engine, no peaks-worker.js", measures)

        def zip_round():
            ok = pg.evaluate("""async () => { const { work } = await import("./static/esporta-dati.js");
                const name = new TextEncoder().encode("a/b.txt"), data = new TextEncoder().encode("invented bytes"), p = new Uint8Array(6 + name.length + data.length), v = new DataView(p.buffer);
                v.setUint16(0, name.length, true); v.setUint32(2, data.length, true); p.set(name, 6); p.set(data, 6 + name.length);
                const z = new Uint8Array((await work({ op: "zip", packed: p.slice().buffer })).zip), back = new Uint8Array((await work({ op: "unzip", zip: z.slice().buffer })).packed);
                return z[0] === 0x50 && z[1] === 0x4b && back.length === p.length && back.every((b, i) => b === p[i]); }""")
            assert ok, "zip then unzip did not give the packed entries back"
            assert any(u.endswith("mzlab.localhost/zip") for u in asked) and any(u.endswith("mzlab.localhost/unzip") for u in asked)
        step("export and import pack through the native zip/unzip routes", zip_round)

        def graph():
            r = pg.evaluate("""async () => { const { msnCompleta } = await import("./static/rust-msngrafo.js");
                try { await msnCompleta("{"); return "no error"; } catch (e) { return String(e); } }""")
            assert "error_key" in r, r
            assert not [u for u in asked if "/wasm-feat/" in u], "the app fetched wasm-feat/"
        step("a saved graph without its view goes to the native engine", graph)

        # the worker of the app is the native shim: the four messages of the WASM worker (module, policy, budget, down) would come back as errors here (#7642)
        def only_known_operations():
            assert not refused, "the engine refused: " + "; ".join(refused)
        step("the page sends the engine no operation it has not", only_known_operations)
        b.close()
finally:
    page.shutdown(); eng.terminate()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
