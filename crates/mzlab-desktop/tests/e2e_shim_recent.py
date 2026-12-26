"""The «Recent» list of the start page (shim -> mzlab/web/recent-list.js), in Chromium without Tauri and without the engine: the list the app gives is drawn under the
drop area (a group in words, a missing entry greyed and removable), a click opens the entry through `recent_open` and hands the files to the page, «Clear recent» empties it.
Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_recent.py"""
import json, re, sys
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
page = ThreadingHTTPServer(("127.0.0.1", 8864), partial(Quiet, directory=str(DIST)))
threading.Thread(target=page.serve_forever, daemon=True).start()
FAKE = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", "[]")
LIST = [
    {"i": 0, "name": "run-a.mzML", "n": 1, "parent": "data", "kind": "file", "opened": 1765000000, "missing": False},
    {"i": 1, "name": "", "n": 3, "parent": "batch", "kind": "file", "opened": 1764000000, "missing": False},
    {"i": 2, "name": "gone.mzML", "n": 1, "parent": "old", "kind": "file", "opened": 1763000000, "missing": True},
    {"i": 3, "name": "", "n": 5, "parent": "batch", "folders": 2, "kind": "file", "opened": 1762000000, "missing": False},
]
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
        ctx.add_init_script(FAKE); ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
        ctx.add_init_script("window.__RECENT = %s; window.__RECENT_FILES = [{ id: 7, name: 'run-a.mzML', size: 1234 }];" % json.dumps(LIST))
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
        pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
        pg.goto("http://127.0.0.1:8864/index.html")
        pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('header') && !!window.I18N", timeout=60000)
        def listed():
            pg.wait_for_selector("#recent li", timeout=15000)
            txt = pg.inner_text("#recent")
            assert "Recent" in txt and "run-a.mzML" in txt and "3 files from batch" in txt and "5 files from 2 folders" in txt and "not found" in txt, txt
            assert pg.is_disabled("#recent li:nth-child(3) .recent-open"), "a missing entry must not open"
            assert not pg.is_disabled("#recent li:nth-child(1) .recent-open")
            assert pg.evaluate("[...I18N.late]") == [], "a key of the list was asked for before the rest of the catalog"
            assert pg.query_selector("#recent li:nth-child(1) .recent-x") is None, "only a missing entry has a remove button"
        step("the list is drawn: file, group in words, missing entry greyed", listed)
        def opened():
            pg.evaluate("() => { window.upload = (files, into) => { window.__UP = [files.map(f => f.name), into, files.map(f => f.type)]; }; }")
            pg.click("#recent li:nth-child(1) .recent-open")
            pg.wait_for_function("!!window.__UP", timeout=10000)
            up = pg.evaluate("window.__UP"); assert up[0] == ["run-a.mzML"] and up[1] == "data" and "id=7" in up[2][0], up
            assert "recent_open" in pg.evaluate("window.__CALLS")
        step("a click opens the entry again and hands its files to the page", opened)
        def from_menu():                                   # File > Open Recent (macOS): the engine sends the registered files as an event
            pg.evaluate("() => { window.__UP = null; }")
            pg.wait_for_function("!!(window.__LISTEN && window.__LISTEN['recent-opened'])", timeout=10000)
            pg.evaluate("() => window.__LISTEN['recent-opened']({ payload: [{ id: 9, name: 'menu.mzML', size: 5 }] })")
            pg.wait_for_function("!!window.__UP", timeout=10000)
            up = pg.evaluate("window.__UP"); assert up[0] == ["menu.mzML"] and up[1] == "data" and "id=9" in up[2][0], up
        step("an entry chosen in File > Open Recent reaches the page like a drop", from_menu)
        def moved():                                       # an opening since the list was drawn moved every entry down by one: the click still opens the entry it names
            pg.evaluate("() => { window.__KEEP = window.__RECENT; window.__RECENT = [{ i: 0, name: 'newer.mzML', n: 1, parent: 'data', kind: 'file', opened: 1766000000, missing: false }, ...window.__RECENT.map(r => ({ ...r, i: r.i + 1 }))]; window.__UP = null; }")
            assert "newer.mzML" not in pg.inner_text("#recent"), "the list was drawn again too early for this check"
            pg.click("#recent li:nth-child(2) .recent-open")
            pg.wait_for_function("!!window.__UP", timeout=10000)
            assert pg.evaluate("window.__RECENT_I") == 2, pg.evaluate("window.__RECENT_I")
            pg.wait_for_function("document.querySelector('#recent li').innerText.includes('newer.mzML')", timeout=10000)      # and the list follows
        step("an entry opens its own files after the list of the app changed", moved)
        def told():                                        # the engine says that the list changed (a drop, a dialog): New session finds it up to date
            pg.evaluate("() => { window.__RECENT = window.__KEEP; window.__LISTEN['recent-changed']({}); }")
            pg.wait_for_function("!document.querySelector('#recent').innerText.includes('newer.mzML')", timeout=10000)
        step("the list is drawn again when the app notes an opening", told)
        def removed():
            pg.click("#recent li:nth-child(3) .recent-x")
            pg.wait_for_function("document.querySelectorAll('#recent li').length === 3", timeout=10000)
            assert "gone.mzML" not in pg.inner_text("#recent")
        step("a missing entry is removed by its ×", removed)
        def cleared():
            pg.click("#recent .recent-head button")
            pg.wait_for_function("document.getElementById('recent').hidden", timeout=10000)
        step("Clear recent empties the list and hides it", cleared)
        def public():
            pg.evaluate("""() => { const run = (name, bytes) => ({ name, known: true, bytes, files: [{ path: name, url: 'x', bytes, md5: null }] });
              window.__PUBLIC = { schema: 'public-files/1', archive: 'MassIVE', id: 'MSV000999999', page: 'https://massive.ucsd.edu/', title: '', license: '', wanted: null, scan: null, saved: false, runs: [run('raw/A.raw', 5e6), run('raw/B.raw', null)] };
              window.__PUBLIC_FILES = [{ id: 77, name: 'A.raw', size: 5e6 }]; window.__GIVEN = []; CartCarica.give = async (files, into) => { window.__GIVEN.push(...files.map(f => [f.name, f.size, f.type, into])); }; }""")
            pg.click("#linkpick"); pg.fill("#pl-in", "bad"); pg.keyboard.press("Enter")
            pg.wait_for_function("document.querySelector('#pl-msg').classList.contains('bad')", timeout=10000)
            pg.fill("#pl-in", "MSV000999999"); pg.keyboard.press("Enter")
            pg.wait_for_selector("#pl-list li", timeout=10000); pg.check("#pl-list li:first-child input"); pg.click("#pl-go")
            pg.wait_for_function("window.__GIVEN.length === 1", timeout=10000)
            assert pg.evaluate("window.__PUBLIC_ASKED") == ["raw/A.raw"]
            assert pg.evaluate("window.__GIVEN[0]") == ["A.raw", 5000000, "application/x-mzlab-file;id=77", "data"], pg.evaluate("window.__GIVEN[0]")
        step("Open link: the engine of the app lists and downloads (MassIVE too), the page gets the files by number", public)
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
