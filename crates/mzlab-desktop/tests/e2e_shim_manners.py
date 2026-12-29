"""The desktop shim's manners, in Chromium, without Tauri and without the engine: the page of the desktop (dist/, made by prepare.py) with the fake `window.__TAURI__`.
Each rule of an app that must not look like a browser is asserted on events the page receives: no page menu (fields and selected text keep theirs), no reload / find / print /
view-source / back keys, no Ctrl + wheel or pinch zoom, no ghost of a dragged image or link, no question about the browser storage; and on the computed style: the chrome cannot be selected and shows an arrow, tables
and fields stay selectable. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_manners.py"""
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
PAGE_PORT = page.server_address[1]
threading.Thread(target=page.serve_forever, daemon=True).start()
FAKE = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", "[]")
UA = {"windows": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36",
      "mac": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Safari/605.1.15"}
# does the page see the default action cancelled? (dispatchEvent is false when a listener called preventDefault)
CANCELLED = """([kind, init, sel]) => { const t = sel ? document.querySelector(sel) : document.body;
  const E = {contextmenu: MouseEvent, keydown: KeyboardEvent, wheel: WheelEvent, dragstart: Event}[kind];
  return !t.dispatchEvent(new E(kind, {bubbles: true, cancelable: true, ...init})); }"""
MAKE = """() => { document.body.insertAdjacentHTML('beforeend', '<div id="mx"><input id="mx-in"><textarea id="mx-ta"></textarea><img id="mx-img" alt="" src="data:image/gif;base64,R0lGODlhAQABAAAAACw="><a id="mx-a" href="#x">a link</a>' +
  '<table id="mx-tb"><tr><td id="mx-td">1.0</td></tr></table><p id="mx-p">a value</p></div>'); }"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        for system, ua in UA.items():
            ctx = b.new_context(user_agent=ua); ctx.add_init_script(FAKE)
            # no engine here: without this the page also reloads once to recover it (engine-recupera.js), at any moment of the steps
            ctx.add_init_script("try{sessionStorage.setItem('mzlab.engineRecover','1')}catch(_){}")
            ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
            pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
            pg.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html")
            pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('header')", timeout=60000)
            def stays():
                pg.evaluate("() => new Promise(r => setTimeout(r, 1500))")
                assert pg.evaluate("performance.getEntriesByType('navigation')[0].type") != "reload", "the page reloaded by itself: files it had just taken are lost"
                # the Windows window serves the page on a trustworthy origin, so the registration of the site would succeed there and cache the program again (#7648)
                regs = pg.evaluate("async () => (await navigator.serviceWorker.getRegistrations()).map(r => r.scope)")
                assert not regs and not pg.evaluate("() => !!navigator.serviceWorker.controller"), f"the app registered a service worker: {regs}"
                assert not (DIST / "sw.js").exists(), "the package carries sw.js, which the page of the site registers"
            step(f"{system}: the first start never reloads the page and registers no service worker", stays)
            pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('header')", timeout=60000)
            pg.evaluate(MAKE)
            ev = lambda kind, init=None, sel=None: pg.evaluate(CANCELLED, [kind, init or {}, sel])
            def menu():
                assert ev("contextmenu"), "a right click on empty space opens the page menu"
                assert ev("contextmenu", sel="#mx-p"), "a right click on plain text opens the page menu"
                assert not ev("contextmenu", sel="#mx-in") and not ev("contextmenu", sel="#mx-ta"), "a text field keeps its menu (Cut, Copy, Paste)"
                pg.evaluate("() => { const r = document.createRange(); r.selectNodeContents(document.getElementById('mx-p')); const g = getSelection(); g.removeAllRanges(); g.addRange(r); }")
                assert not ev("contextmenu", sel="#mx-p"), "selected text keeps its Copy menu"
                pg.evaluate("() => getSelection().removeAllRanges()")
            step(f"{system}: the page menu is suppressed, fields and selected text keep theirs", menu)
            def keys():
                for name, init in [("F5", {"key": "F5"}), ("Ctrl+R", {"key": "r", "ctrlKey": True}), ("Cmd+R", {"key": "r", "metaKey": True}), ("Ctrl+F", {"key": "f", "ctrlKey": True}),
                                   ("Ctrl+P", {"key": "p", "ctrlKey": True}), ("Ctrl+U", {"key": "u", "ctrlKey": True}), ("Alt+Left", {"key": "ArrowLeft", "altKey": True}), ("Backspace", {"key": "Backspace"})]:
                    assert ev("keydown", init), f"{name} still does its browser thing"
                assert not ev("keydown", {"key": "Backspace"}, "#mx-in"), "Backspace in a field must delete"
                for name, init in [("Ctrl+C", {"key": "c", "ctrlKey": True}), ("a", {"key": "a"})]:
                    assert not ev("keydown", init), f"{name} must reach the page"
            step(f"{system}: browser-only keys do nothing, the others pass", keys)
            def zoom():
                assert ev("wheel", {"ctrlKey": True, "deltaY": -100}), "Ctrl + wheel (pinch) zooms the page"
                assert not ev("wheel", {"deltaY": -100}), "the wheel alone must scroll"
            step(f"{system}: pinch and Ctrl + wheel never zoom the page", zoom)
            def drag():
                assert ev("dragstart", sel="#mx-img") and ev("dragstart", sel="#mx-a"), "an image or a link is dragged as a ghost"
                assert not ev("dragstart", sel="#mx-p"), "text may be dragged"
            step(f"{system}: images and links are not dragged", drag)
            def style():
                css = lambda sel, prop: pg.evaluate("([s, p]) => getComputedStyle(document.querySelector(s))[p]", [sel, prop])
                assert css("header", "userSelect") == "none", "the header is selectable text"
                assert css("#sb-toggle", "userSelect") == "none" and css("#sb-toggle", "cursor") == "pointer", "buttons select or show no hand"
                assert css("#mx-td", "userSelect") == "text" and css("#mx-in", "userSelect") == "text", "a table or a field cannot be selected"
                assert css("#mx-p", "userSelect") != "none", "a value cannot be selected"
                assert css("html", "overscrollBehaviorY") == "none", "the page bounces or swipes back"
            step(f"{system}: chrome is not text, results and fields stay selectable", style)
            def no_room_asked():                                 # the site copies the files, the app reads them where they are: no question about the storage of the browser (quota-lotto.js)
                # upload0 and not upload, which waits for the engine this page does not have
                pg.evaluate("""() => { navigator.storage.estimate = async () => ({ usage: 0, quota: 1e6 }); window.__done = false;
                  const big = n => Object.defineProperty(new File(['x'], `big${n}.mzML`), 'size', { value: 60 << 20 });
                  upload0([1, 2].map(big), 'data', document.getElementById('up'), new AbortController().signal).catch(() => {}).then(() => { window.__done = true; }); }""")
                pg.wait_for_function("window.__done || !!document.getElementById('quotadlg')?.open", timeout=30000)
                assert not pg.evaluate("!!document.getElementById('quotadlg')?.open"), "the app asked for room in the storage of the browser"
            step(f"{system}: a batch bigger than the browser storage opens without a question", no_room_asked)
            ctx.close()
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
