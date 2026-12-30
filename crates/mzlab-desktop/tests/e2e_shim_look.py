"""The page tells the app its background colour (shim -> `window_look`), so the next window opens in it, in Chromium without Tauri and without the engine: at start,
and after every change of theme or tone the colour the page really shows is sent, once per change. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_look.py"""
import re, sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import threading
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import lib  # noqa: F401,E402  (its wait_for_function polls: the page CSP forbids eval)
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + (str(e) or repr(e))[:900]))
if not (DIST / "index.html").exists():
    print("  ", ("dist", "FAIL run tools/build_site.py and crates/mzlab-desktop/prepare.py first")); sys.exit(1)
class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
page = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(DIST)))
PORT = page.server_address[1]
threading.Thread(target=page.serve_forever, daemon=True).start()
FAKE = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", "[]")
SHOWN = "() => { const g = e => getComputedStyle(e).backgroundColor; const b = g(document.body); return /(, 0\\)|transparent)$/.test(b) ? g(document.documentElement) : b; }"
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36", color_scheme="light")
        ctx.add_init_script(FAKE); ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
        pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
        pg.goto(f"http://127.0.0.1:{PORT}/index.html")
        pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('header')", timeout=60000)
        def sent(want_dark=None):
            shown = pg.evaluate(SHOWN)
            pg.wait_for_function("() => (window.__LOOK || []).length > 0 && window.__LOOK[window.__LOOK.length - 1] === %r" % shown, timeout=10000)
            return shown
        def at_start():
            c = sent(); assert re.match(r"rgb\(\d+, \d+, \d+\)$", c), c
        step("the colour the page shows is sent at start", at_start)
        seen = {}
        for theme in ("light", "dark"):
            def change(theme=theme):
                pg.evaluate("t => document.documentElement.setAttribute('data-theme', t)", theme); seen[theme] = sent()
            step(f"{theme} theme: its background is sent", change)
        step("light and dark are different colours", lambda: (_ for _ in ()).throw(AssertionError(seen)) if seen.get("light") == seen.get("dark") else None)
        def tone():
            pg.evaluate("() => { const r = document.documentElement; r.setAttribute('data-theme', 'light'); r.setAttribute('data-tone', 'sage'); }"); sent()
            n = len(pg.evaluate("window.__LOOK")); lib.frames(pg, 40)
            assert len(pg.evaluate("window.__LOOK")) == n, "a colour already sent is sent again"
        step("a tone is sent, and nothing is sent twice", tone)
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
