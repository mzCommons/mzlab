"""Service worker cache-first by site version (mzlab/web/sw.js, tools/build_site.py seal_sw): three builds of the site served one after the other
to the same browser, with the headers of GitHub Pages (ETag, max-age=600). Build the site first: python tools/build_site.py.
1 a normal reload after a deploy shows the new version at once (static/version.js) and the page never mixes files of two builds;
2 the old cache goes, the new one is filled, and the next reload asks the server for no static file at all (cache-first);
3 «Delete everything» (QQRESET.wipe, then the reload it does) brings the newest version although the HTTP cache holds the old files;
4 a page that stays open across a deploy goes on with the files of its own version, and says so when one is gone;
5 ?nav=cache (opt-in): a load with no page request, the old version after a deploy, then the notice «New version ready», then the new version after «Reload»."""
import hashlib, json, re, shutil, socket, subprocess, sys, tempfile, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlparse
from playwright.sync_api import sync_playwright
from lib import ROOT, wait_for_js, free_port

def serve(port: int, wd: Path):
    class Pages(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.0"
        def log_message(self, *a): pass
        def do_GET(self):
            p = unquote(urlparse(self.path).path)
            root = Path((wd / "root.txt").read_text())
            f = root / (p.lstrip("/") or "index.html")
            if f.is_dir(): f = f / "index.html"
            if not f.is_file():
                self.send_response(404); self.send_header("Content-Length", "0"); self.end_headers(); return
            with open(wd / "hits.log", "a") as h: h.write(p + "\n")
            data = f.read_bytes(); etag = '"' + hashlib.md5(data).hexdigest() + '"'
            if self.headers.get("If-None-Match") == etag:
                self.send_response(304); self.send_header("ETag", etag); self.send_header("Content-Length", "0"); self.end_headers(); return
            ct = {"js": "text/javascript", "html": "text/html", "css": "text/css", "json": "application/json", "wasm": "application/wasm"}.get(f.suffix[1:], "application/octet-stream")
            self.send_response(200); self.send_header("Content-Type", ct); self.send_header("ETag", etag); self.send_header("Cache-Control", "max-age=600")
            self.send_header("Content-Length", str(len(data))); self.end_headers()
            try: self.wfile.write(data)
            except ConnectionError: pass
    class Srv(ThreadingHTTPServer):
        request_queue_size = 256; daemon_threads = True
        def handle_error(self, *a): pass
    Srv(("127.0.0.1", port), Pages).serve_forever()


if len(sys.argv) > 1 and sys.argv[1] == "--serve":
    serve(int(sys.argv[2]), Path(sys.argv[3])); sys.exit(0)


SITE = ROOT / "site"
work = Path(tempfile.mkdtemp(prefix="sw_versione_"))
state: dict = {}


def build(name: str, version: str):
    """A copy of the built site whose static/version.js and index.html differ, sealed again (new cache name, new sw-manifest)."""
    d = work / name
    shutil.copytree(work / "n0", d)
    (d / "static" / "version.js").write_text(f'window.MZLAB_VERSION = "{version}";\nwindow.MZLAB_COMMIT = "{version}";\n', encoding="utf-8")
    (d / "static" / "e2e-worker.js").write_text("fetch('version.js').then(r => r.text()).then(t => postMessage(t));\n", encoding="utf-8")
    (d / "index.html").write_text((d / "index.html").read_text(encoding="utf-8") + f"<!-- {version} -->", encoding="utf-8")
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--build-json", "--out", str(d)], check=True, stdout=subprocess.DEVNULL)


class Hits:
    """Requests the server process has answered since the last clear(), counted by path (the server writes them to a log file)."""
    def __init__(self, path: Path): self.path = path
    def clear(self): self.path.write_text("")
    def get(self, k, d=0): return self._all().get(k, d)
    def items(self):
        return self._all().items()
    def _all(self):
        out = {}
        for ln in self.path.read_text().split("\n"):
            if ln: out[ln] = out.get(ln, 0) + 1
        return out


class Root:
    """Which build the server process serves (a file it reads on every request)."""
    def __init__(self, path: Path): self.path = path
    def __setitem__(self, k, v): self.path.write_text(str(v))


errs = []
V0: list = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: print("  ", (name, "FAIL " + repr(e)[-700:].replace("\\n", " "))); errs.append(name)


def static_hits(): return {k: v for k, v in state["hits"].items() if k.startswith("/static/") and not k.endswith(("manifest.json", "build.json"))}


def wait_big(pg, timeout=90):
    """Vendor files (Ketcher, openchemlib) go to the cache of big files when their download ends: a warm reload before that asks for them again.
    The page asks for the parts of Ketcher one after the other (first-paint.js `warm`), so the list is the one of the site, not only what was asked until now."""
    parts = json.loads((work / "n0" / "static" / "ketcher-files.json").read_text(encoding="utf-8"))
    pg.evaluate("window.MZLAB_WARM_KETCHER()")          # at once, not at the next idle moment (no effect when it already started)
    want = json.dumps(sorted({k for k, _ in state["hits"].items() if k.startswith("/static/vendor/")} | {"/static/vendor/ketcher/" + f for f in parts}))
    wait_for_js(pg, """(async () => { const ps = %s, n = (await caches.keys()).find(k => k.startsWith('mzlab-big-')); if (!n) return !ps.length;
        const c = await caches.open(n); for (const p of ps) if (!(await c.match(new URL(p, location.origin).href))) return false; return true; })()""" % want, timeout * 1000)


# with the debugger of Playwright attached, Chromium may stop the older worker in the middle of its requests: started again, it gives way only after 30 s with no event. A wait of just
# 30 s ends at that very moment, and the reload after it is lost
TAKEOVER = 60000


def wait_cache(pg, app, timeout=150):
    """Waits for the background fill of the cache `app`; a page request now and then wakes a worker the browser stopped (the fill resumes where it was)."""
    t0 = time.time()
    while time.time() - t0 < timeout:
        if pg.evaluate("""async app => {
            for (let i = 0; i < 6; i++) {
                if (await caches.match('.fill-done', {cacheName: 'mzlab-app-' + app})) return true;
                await new Promise(r => setTimeout(r, 500));
            }
            fetch('static/version.js').then(r => r.text());
            return false; }""", app): return
    # what is missing tells a slow fill from one that stopped: the files of the manifest the cache does not hold, and what the worker said
    why = pg.evaluate("""async app => { const j = await (await fetch('static/sw-manifest.json', {cache: 'no-store'})).json(), k = await caches.keys(), n = 'mzlab-app-' + app;
        const have = k.includes(n) ? new Set((await (await caches.open(n)).keys()).map(r => new URL(r.url).pathname)) : new Set();
        const miss = Object.keys(j.files).filter(f => !have.has(new URL(f, location.href).pathname));
        return {light: window.LEGGERA && window.LEGGERA.state(), caches: k, manifest_app: j.app, stored: have.size, of: Object.keys(j.files).length, missing: miss.filter(f => !(j.nofill || []).includes(f)).slice(0, 8), n_missing: miss.length}; }""", app)
    raise AssertionError("the cache of " + app + " was not filled in time: " + json.dumps(why))


# a machine of the usual kind whatever the runner is: Light mode (leggera.js) stops the background fill of the cache on 2 cores, 2 GB, battery or data saving, and this test is about the cache
NORMAL = "Object.defineProperty(Navigator.prototype,'hardwareConcurrency',{get:()=>8,configurable:true});Object.defineProperty(Navigator.prototype,'deviceMemory',{get:()=>8,configurable:true});if(navigator.getBattery)navigator.getBattery=()=>Promise.resolve({charging:true,level:1,addEventListener(){}});"
SKIP = NORMAL + "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}"
try:
    if not (SITE / "sw.js").is_file(): raise SystemExit("build the site first: python tools/build_site.py")
    # build 0 is site/ sealed again: many e2e tests copy or write files into the shared site/ (lib_msngrafo, the reader modules...), and a file that
    # differs from sw-manifest.json is never cached (the worker checks each one), so the fill of build 0 could not end; the files are named on stderr
    shutil.copytree(SITE, work / "n0")
    _man = json.loads((work / "n0" / "static" / "sw-manifest.json").read_text(encoding="utf-8"))["files"]
    _stale = [f for f, h in _man.items() if not (work / "n0" / f).is_file() or hashlib.sha256((work / "n0" / f).read_bytes()).hexdigest() != h]
    if _stale: print(f"WARN site/ was not sealed: {len(_stale)} files differ from static/sw-manifest.json, e.g. {_stale[:8]}; build 0 is sealed again", file=sys.stderr)
    if _stale: subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--build-json", "--out", str(work / "n0")], check=True, stdout=subprocess.DEVNULL)
    for n, v in (("n1", "N1"), ("n2", "N2")): build(n, v)
    app = {n: re.search(r'APPV = "(\w+)"', (work / n / "sw.js").read_text()).group(1) for n in ("n0", "n1", "n2")}
    assert len(set(app.values())) == 3, app
    port = free_port()
    state["root"] = Root(work / "root.txt"); state["root"]["x"] = work / "n0"; state["hits"] = Hits(work / "hits.log"); state["hits"].clear()
    srv = subprocess.Popen([sys.executable, __file__, "--serve", str(port), str(work)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(200000):         # connect until the server listens (refused connections return at once)
        try: socket.create_connection(("127.0.0.1", port), timeout=1).close(); break
        except OSError: pass
    URL = f"http://127.0.0.1:{port}/"
    with sync_playwright() as p:
        b = p.chromium.launch(); ctx = b.new_context(); ctx.add_init_script(SKIP)
        pg = ctx.new_page()
        said = []; pg.on("pageerror", lambda e: said.append(str(e)[:300])); pg.on("console", lambda m: m.type == "error" and said.append(m.text[:300]))
        ver = lambda: pg.evaluate("window.MZLAB_VERSION")
        def first():
            pg.goto(URL); pg.wait_for_function("navigator.serviceWorker.controller !== null", timeout=30000)
            wait_cache(pg, app["n0"])
            V0.append(ver())
        step("build 0: the worker takes control and fills its cache", first)
        def reload_new():
            state["root"]["x"] = work / "n1"; state["hits"].clear()
            pg.reload(); pg.wait_for_load_state("load")
            assert ver() == "N1", ("normal reload after a deploy still shows", ver())
            body = pg.evaluate("fetch('static/version.js').then(r => r.text())")
            assert "N1" in body, body
        step("a normal reload after a deploy shows the new version at once", reload_new)
        def page_n_keeps_n():
            wait_cache(pg, app["n1"])
            # the worker writes `.fill-done` and then deletes the earlier caches (sw.js `llenar`): wait for the deletion, then assert on the keys
            try: wait_for_js(pg, "caches.keys().then(k => !k.some(x => x.endsWith(%s)))" % json.dumps(app["n0"]), timeout=TAKEOVER)
            except Exception: pass
            keys = pg.evaluate("caches.keys()")
            assert not any(k.endswith(app["n0"]) for k in keys), keys
            assert any(k.endswith(app["n1"]) for k in keys), keys
        step("the old cache goes, the new one is filled", page_n_keeps_n)
        def cache_first():
            # the page fetches OpenChemLib ahead in an idle moment (shell.js prefetchIdle, 3 s after the engine is ready plus at most 8 s of idle wait: on a loaded runner the engine alone takes tens of seconds, so the wait is as long as wait_big's): a reload before that moment
            # would meet the first request of the file, which is no miss of the cache
            try: wait_for_js(pg, "!!document.querySelector('link[rel=modulepreload][href*=openchemlib]')", timeout=90000)
            except Exception:       # which step of the start stopped: the engine, the light mode or the idle moment
                raise AssertionError("OpenChemLib was not fetched ahead in 90 s: " + json.dumps(pg.evaluate("""() => ({ready: window.qqReady, light: window.LEGGERA && window.LEGGERA.state(),
                    view: document.visibilityState, boot: (document.querySelector('#boot-timer, #ldboot, [role=alert]') || {}).textContent, text: document.body.innerText.slice(0, 300)})""")) + " errors: " + json.dumps(said[-5:]))
            wait_big(pg); state["hits"].clear(); pg.reload(); pg.wait_for_load_state("load")
            assert ver() == "N1"
            h = static_hits()
            assert not h, ("static files asked to the server on a warm reload", list(h)[:8])
            assert state["hits"].get("/sw.js", 0) <= 1, state["hits"].get("/sw.js")
        step("a warm reload asks the server for no static file (cache-first)", cache_first)
        def no_mix():
            # the server is already N2, the page (N1) asks for an uncached-in-this-load file: it still gets N1 bytes from the cache of N1
            state["root"]["x"] = work / "n2"
            body = pg.evaluate("fetch('static/version.js').then(r => r.text())")
            assert "N1" in body, ("the page of build N1 got a file of build N2", body)
        step("the page of one build never gets a file of the next (cache of the worker that controls it)", no_mix)
        def open_page_keeps_its_version():
            # another tab takes N2: its worker replaces the one of N1 and fills its cache; the page of N1, still open, goes on with N1 (a script of N2 on top of it broke Flow)
            other = ctx.new_page(); other.goto(URL); other.wait_for_load_state("load")
            assert other.evaluate("window.MZLAB_VERSION") == "N2"
            wait_cache(other, app["n2"])
            wait_for_js(other, "navigator.serviceWorker.getRegistration().then(r => !r.waiting && !r.installing)", timeout=TAKEOVER)
            read = "fetch('static/version.js').then(r => r.text())"
            in_worker = "new Promise((ok, no) => { const w = new Worker('static/e2e-worker.js'); w.onmessage = e => { w.terminate(); ok(e.data); }; w.onerror = () => no(new Error('worker')); })"
            for tab, want in ((pg, "N1"), (other, "N2")):
                assert want in tab.evaluate(read), ("the page of " + want + " got a file of another build", tab.evaluate(read))
            assert "N1" in pg.evaluate(in_worker), "a worker of the page of N1 got a file of another build"
            assert any(k.endswith(app["n1"]) for k in pg.evaluate("caches.keys()")), "the cache of N1 went while its page was open"
            assert not pg.locator("#sw-nuova").count(), "nothing to say: every file of N1 is there"
            # a file of N1 that no cache has any more: the page is told
            pg.evaluate("app => caches.open('mzlab-app-' + app).then(c => c.delete(new URL('static/version.js', location.href).href))", app["n1"])
            assert "N2" in pg.evaluate(read)
            note = pg.locator("#sw-nuova[role=status]"); note.wait_for(state="visible", timeout=30000)
            assert note.locator("span").inner_text().strip() == "mzLab was updated. Reload to go on: your files stay.", note.inner_text()
            other.close()
        step("a page that stays open keeps its version when another tab takes the next one", open_page_keeps_its_version)
        def update():
            pg.reload(); pg.wait_for_load_state("load")
            assert ver() == "N2", ver()
            wait_cache(pg, app["n2"])
            pg.reload(); pg.wait_for_load_state("load"); assert ver() == "N2"
            # the cache of N1 stayed while its page was open; the worker looks again a moment after a page load
            try: wait_for_js(pg, "caches.keys().then(k => !k.some(x => x.endsWith(%s)))" % json.dumps(app["n1"]), timeout=60000)
            except Exception: pass
            keys = pg.evaluate("caches.keys()")
            assert not any(k.endswith((app["n0"], app["n1"])) for k in keys), keys
        step("the next navigation takes build N2 and its worker replaces the cache", update)
        def after_wipe(n):
            # the address reset.js gives (?ripn=<nonce>): the page reloads once by itself, and then its files come through the new worker
            pg.goto(URL + f"?riparti=1&ripn=t{n}")
            pg.wait_for_function(f"sessionStorage.getItem('mzlab.coiReload') === 't{n}' && navigator.serviceWorker.controller !== null && window.qqReady", timeout=60000)
        def reset_full():
            state["root"]["x"] = work / "n0"       # the server goes back to the first build: the newest one the user can reach is now N0
            r = pg.evaluate("QQRESET.wipe('all').then(x => x.sw)")
            state["hits"].clear()
            after_wipe(1)
            assert ver() == V0[0], ("Delete everything kept a file of a newer or older build than the server's", ver())
            state["root"]["x"] = work / "n1"
            pg.evaluate("QQRESET.wipe('all')")
            after_wipe(2)
            assert ver() == "N1", ("Delete everything did not bring the newest version", ver())
        step("«Delete everything» brings the newest version although the HTTP cache holds the old files", reset_full)
        # ?nav=cache, in a browser profile of its own: the default flow above is untouched
        state["root"]["x"] = work / "n0"
        ctx2 = b.new_context(); ctx2.add_init_script(SKIP); pc = ctx2.new_page()
        verc = lambda: pc.evaluate("window.MZLAB_VERSION")
        def nav_cache_first():
            pc.goto(URL + "?nav=cache"); pc.wait_for_function("navigator.serviceWorker.controller !== null && (window.crossOriginIsolated || !NOMI.ISOLATES)", timeout=60000)
            wait_cache(pc, app["n0"]); wait_big(pc)
            if not pc.evaluate("NOMI.ISOLATES"): pc.goto(URL + "?nav=cache"); pc.wait_for_load_state("load")      # WebKit has no isolating reload: the worker sees the switch at the second load
            state["hits"].clear()
            pc.goto(URL); pc.wait_for_load_state("load")                   # the switch is remembered: the plain address is cache first too
            assert verc() == V0[0], verc()
            assert state["hits"].get("/", 0) == 0, ("nav=cache asked the server for the page", dict(state["hits"].items()))
        step("nav=cache: a warm load asks the server for no page", nav_cache_first)
        def nav_cache_deploy():
            state["root"]["x"] = work / "n1"
            pc.reload(); pc.wait_for_load_state("load")
            assert verc() == V0[0], ("nav=cache: the first load after a deploy is the cached version", verc())
            body = pc.evaluate("fetch('static/version.js').then(r => r.text())")
            assert V0[0] in body, ("the page of the cached build got a file of the new one", body)
            note = pc.locator("#sw-nuova[role=status]")
            note.wait_for(state="visible", timeout=150000)
            # the text comes from the catalogue loaded at start-up (lang/<L>/more-press-xic.js), not from the key
            assert note.locator("span").inner_text().strip() == "New version ready", note.inner_text()
            assert note.get_by_role("button").inner_text().strip() == "Reload", note.inner_text()
            assert verc() == V0[0], "no reload by itself"
            with pc.expect_navigation(): note.get_by_role("button").click()
            pc.wait_for_load_state("load")
            assert verc() == "N1", ("nav=cache: Reload did not bring the new version", verc())
            assert "N1" in pc.evaluate("fetch('static/version.js').then(r => r.text())")
            assert not pc.locator("#sw-nuova").count()
        step("nav=cache: old version after a deploy, then the notice, then the new version after Reload", nav_cache_deploy)
        def nav_cache_after():
            wait_cache(pc, app["n1"])
            for _ in range(60):
                if not any(k.endswith(app["n0"]) for k in pc.evaluate("caches.keys()")): break
                pc.evaluate("new Promise(r => setTimeout(r, 500))")
            keys = pc.evaluate("caches.keys()")
            assert not any(k.endswith(app["n0"]) for k in keys), keys
            pc.reload(); pc.wait_for_load_state("load"); assert verc() == "N1"
        step("nav=cache: the new version's worker drops the old cache and stays", nav_cache_after)
        ctx2.close()
        b.close()
    srv.terminate()
finally:
    shutil.rmtree(work, ignore_errors=True)
print("FAIL:", errs) if errs else print("OK e2e_sw_versione")
sys.exit(1 if errs else 0)
