"""Start guard (issue #6122; mzlab/web/reset.js `guard`): a start that does not end must never leave a dead page. A profile that holds an old service worker and an old
cache, and an engine .wasm that never arrives (a server that does not answer stands for a stored state that stalls the start), on the built site with its real engine.
1 a normal start shows no bar (also when it takes longer than the guard time of the test);
2 the start hangs: the bar says so, with the two ways out, while the shell stays on the page; no start state «ready»;
3 «Refresh the app copy»: the old cache and the worker go, the files, the preferences stay, the page starts by itself;
4 «Reset local data»: the files and the preferences go too, the page starts by itself;
5 ?reset=engine as an address does the same as the button and leaves no ?reset in the address (no loop);
6 another tab holds a stored-data lock this page waits for: the bar names the other tab, not a broken profile.
Build the site first: python3 tools/prepara_sito.py. Run from the repo root: python3 tests_e2e/e2e_guardia_avvio.py"""
import os, sys, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlparse
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402
from lib import free_port, wait_for_js  # noqa: E402

SITE = Path(os.environ.get("MZLAB_PIPE_SITE") or ROOT / "site")
WASM = "/static/wasm/mzlab_wasm_bg.wasm"
MIME = {"js": "text/javascript", "html": "text/html", "css": "text/css", "json": "application/json", "wasm": "application/wasm"}
hang = threading.Event()                  # set: the engine .wasm is not answered until the event is cleared (or 120 s)
freed = threading.Event()


class Pages(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"
    def log_message(self, *a): pass
    def do_GET(self):
        p = unquote(urlparse(self.path).path)
        f = SITE / (p.lstrip("/") or "index.html")
        if f.is_dir(): f = f / "index.html"
        if p == WASM and hang.is_set():
            freed.clear(); freed.wait(120)                      # a connection that stays open: the download of a link that stalls
        data = f.read_bytes() if f.is_file() else None
        if data is None:
            self.send_response(404); self.send_header("Content-Length", "0"); self.end_headers(); return
        self.send_response(200); self.send_header("Content-Type", MIME.get(f.suffix[1:], "application/octet-stream"))
        self.send_header("Cache-Control", "no-cache"); self.send_header("Content-Length", str(len(data))); self.end_headers()
        try: self.wfile.write(data)
        except ConnectionError: pass


class Srv(ThreadingHTTPServer):
    request_queue_size = 256; daemon_threads = True
    def handle_error(self, *a): pass


errs: list = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: print("  ", (name, "FAIL " + repr(e)[-700:].replace("\\n", " "))); errs.append(name)


if not (SITE / "static" / "wasm" / "mzlab_wasm_bg.wasm").is_file(): raise SystemExit("build the site with its engine first: python3 tools/prepara_sito.py")
port = free_port(); srv = Srv(("127.0.0.1", port), Pages); threading.Thread(target=srv.serve_forever, daemon=True).start()
URL = f"http://127.0.0.1:{port}/"
SKIP = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}"
# the one isolating reload of a first visit (browser.js isolateOnce) would end a document under the test: the guard of the session is set, as lib.Run.page does
GUARD = "try{sessionStorage.setItem('mzlab.coiReload',new URLSearchParams(location.search).get('ripn')||'1');}catch(_){}"
SEED = """async () => {
  const d = await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab-keep-probe', { create: true });
  const f = await d.getFileHandle('x.bin', { create: true }); const w = await f.createWritable(); await w.write(new Uint8Array([1, 2, 3])); await w.close();
  await (await caches.open('mzlab-app-0old')).put('/a', new Response('1'));
  localStorage.setItem('mzlab.map', '{"pal":"cividis"}');
}"""
STATE = """async () => ({
  opfs: await (async () => { const out = []; for await (const [n] of (await navigator.storage.getDirectory()).entries()) out.push(n); return out; })(),
  caches: await caches.keys(), ls: localStorage.getItem('mzlab.map'), search: location.search,
})"""
DROP_WASM = """async () => { for (const k of await caches.keys()) if (k.startsWith('mzlab-app-')) { const c = await caches.open(k); for (const r of await c.keys()) if (r.url.endsWith('.wasm')) await c.delete(r); } }"""


def started(pg):
    wait_for_js(pg, "window.qqReady && window.AVVIO && AVVIO.stato === 'ready'", 90000)


def filled(pg):
    """The worker has stored the whole site and marked it (a fill that ends later would put the dropped .wasm back)."""
    wait_for_js(pg, "navigator.serviceWorker.ready.then(() => caches.keys()).then(async ks => { for (const k of ks) if (await (await caches.open(k)).match('.fill-done')) return true; return false; })", 90000)


def hung_page(ctx, query="?guardia=2500"):
    """A page whose engine .wasm does not arrive (the copy in the cache is dropped, the server does not answer), up to the bar."""
    hang.set()
    pg = ctx.new_page(); pg.goto(URL + query)
    pg.wait_for_selector("#avvio-guardia", timeout=30000)
    return pg


try:
    with sync_playwright() as p:
        b = p.chromium.launch(); ctx = b.new_context(locale="en-US"); ctx.add_init_script(SKIP); ctx.add_init_script(GUARD)
        pg0 = ctx.new_page(); pg0.on("pageerror", lambda e: errs.append(("pageerror", str(e))))

        def normal():
            pg0.goto(URL + "?guardia=2500"); started(pg0)
            filled(pg0)          # a profile with a worker and a complete app cache, as a student's browser has after a visit
            pg0.evaluate(SEED)
            # long enough for the guard time to pass many times over: a start that ended leaves no bar
            wait_for_js(pg0, "performance.now() > 6000", 20000)
            assert pg0.locator("#avvio-guardia").count() == 0, "a normal start shows the bar"
        step("a normal start shows no bar", normal)

        def reopen_hung():
            pg0.evaluate(DROP_WASM)
            pg0.close()
            pg = hung_page(ctx)
            txt = pg.locator("#avvio-guardia").inner_text()
            assert "longer than usual" in txt and "Refresh the app copy" in txt and "Reset local data" in txt, txt
            assert pg.evaluate("AVVIO.stato") == "pending", "the start is still pending"
            assert pg.locator("#avvio-guardia [data-guard=engine]").is_enabled() and pg.locator("#avvio-guardia [data-guard=all]").is_enabled()
            assert pg.locator("#drop").count() == 1 and pg.is_visible("#drop"), "the shell stays on the page"
            pg.close()
        step("the start hangs: the bar with the two ways out", reopen_hung)

        def refresh_copy():
            pg = hung_page(ctx)
            hang.clear(); freed.set()                                         # the new page must find a network that works
            pg.click("#avvio-guardia [data-guard=engine]")
            wait_for_js(pg, "!location.search.includes('reset') && window.qqReady && AVVIO.stato === 'ready'", 90000)
            s = pg.evaluate(STATE)
            assert "mzlab-app-0old" not in s["caches"], ("the old copy of the site is gone", s)
            assert "mzlab-keep-probe" in s["opfs"] and s["ls"], ("the files and the preferences stay", s)
            assert pg.locator("#avvio-guardia").count() == 0
            pg.close()
        step("«Refresh the app copy»: old copy gone, files and preferences stay", refresh_copy)

        def reset_all():
            pg = ctx.new_page(); pg.goto(URL); started(pg); filled(pg); pg.evaluate(SEED); pg.evaluate(DROP_WASM); pg.close()
            pg = hung_page(ctx)
            hang.clear(); freed.set()
            pg.click("#avvio-guardia [data-guard=all]")
            wait_for_js(pg, "!location.search.includes('riparti') && window.qqReady && AVVIO.stato === 'ready'", 90000)
            s = pg.evaluate(STATE)
            assert "mzlab-keep-probe" not in s["opfs"] and "mzlab-app-0old" not in s["caches"] and not s["ls"], ("everything the user kept is gone", s)
            pg.close()
        step("«Reset local data»: files, preferences and old copy gone", reset_all)

        def address():
            pg = ctx.new_page(); pg.goto(URL); started(pg); pg.evaluate(SEED); pg.close()
            pg = ctx.new_page(); pg.goto(URL + "?reset=engine")
            wait_for_js(pg, "!location.search.includes('reset') && window.qqReady && AVVIO.stato === 'ready'", 90000)
            s = pg.evaluate(STATE)
            assert "mzlab-app-0old" not in s["caches"] and "mzlab-keep-probe" in s["opfs"] and s["ls"], s
            pg.close()
        step("?reset=engine as an address: no loop, files stay", address)

        def other_tab():
            pg = ctx.new_page(); pg.goto(URL); started(pg); filled(pg); pg.evaluate(SEED); pg.evaluate(DROP_WASM)
            holder = ctx.new_page(); holder.goto(URL + "?guardia=600000"); started(holder)
            holder.evaluate("window.__held = new Promise(ok => navigator.locks.request('mzlab-test-stalled', () => new Promise(() => { ok(1); })))")   # held for ever by this tab
            holder.evaluate("window.__held"); holder.evaluate(DROP_WASM)          # the holder's own start stored the .wasm again
            pg.close()
            hang.set()
            pg = ctx.new_page(); pg.goto(URL + "?guardia=2500")
            pg.evaluate("void navigator.locks.request('mzlab-test-stalled', () => {})")        # this page's start waits for the lock the other tab holds
            pg.wait_for_selector("#avvio-guardia", timeout=30000)
            txt = pg.locator("#avvio-guardia").inner_text()
            assert "Another mzLab tab" in txt and "longer than usual" not in txt, txt
            hang.clear(); freed.set(); pg.close(); holder.close()
        step("a lock held by another tab: the bar says so", other_tab)
        b.close()
except Exception as e:
    errs.append(("run", repr(e)[-300:])); print("  FAIL run", repr(e)[-300:])
hang.clear(); freed.set(); srv.shutdown()
print("ERRORS:", errs[:5] if errs else "none")
sys.exit(1 if errs else 0)
