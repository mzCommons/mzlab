"""The «Recent files» menu beside «+» in the Files panel (shim -> mzlab/web/recent-list.js), in Chromium without Tauri and without the engine: the entries the app gives (a group in words,
a missing entry greyed), a choice opens the entry through `recent_open` and hands the files to the page, «Clear recent» empties the list and hides the button.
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
        def menu(shot=""):
            pg.wait_for_selector("#recent", timeout=15000); pg.focus("#recent"); pg.keyboard.press("Enter"); pg.wait_for_selector("#stmenu", timeout=10000)
            if shot: pg.screenshot(path=shot)
            return pg.locator("#stmenu button")
        def listed():
            pg.wait_for_selector("#recent", timeout=15000)
            assert not pg.locator("#sb-panel-file #recent, #opening-options #recent").count(), "the start page has no list"
            got = [x.strip() for x in menu(sys.argv[1] if len(sys.argv) > 1 else "").all_inner_texts()]
            assert got == ["run-a.mzML", "3 files from batch", "gone.mzML", "5 files from 2 folders", "Clear recent"], got
            assert pg.locator("#stmenu [aria-disabled=true]").all_inner_texts() == ["gone.mzML"] and pg.get_attribute("#stmenu [aria-disabled=true]", "title") == "not found"
            assert pg.evaluate("[...I18N.late]") == [], "a key of the list was asked for before the rest of the catalog"
            pg.keyboard.press("Escape"); assert not pg.locator("#stmenu").count() and pg.evaluate("document.activeElement.id") == "recent"
        step("the menu lists the entries: file, group in words, missing entry greyed", listed)
        def same_second():
            pg.evaluate("""() => {
                window.__savedRecent = window.__RECENT;
                const first = window.__RECENT[0];
                window.__RECENT = [{...first, token: "one", missing: true}, {...first, token: "two", i: 1}];
            }""")
            try:
                menu().nth(1).click()
                pg.wait_for_function("window.__RECENT_I !== undefined", timeout=10000)
                assert pg.evaluate("window.__RECENT_I") == 1, pg.evaluate("window.__RECENT_I")
            finally:
                pg.evaluate("window.__RECENT = window.__savedRecent; window.__UP = null")
        step("two matching labels opened in one second: the second entry opens even if the first went missing", same_second)

        def opened():
            pg.evaluate("() => { window.upload = (files, into) => { window.__UP = [files.map(f => f.name), into, files.map(f => f.type)]; }; }")
            menu().nth(0).click()
            pg.wait_for_function("!!window.__UP", timeout=10000)
            up = pg.evaluate("window.__UP"); assert up[0] == ["run-a.mzML"] and up[1] == "data" and "id=7" in up[2][0], up
            assert "recent_open" in pg.evaluate("window.__CALLS")
        step("a choice opens the entry again and hands its files to the page", opened)
        def from_menu():                                   # File > Open Recent (macOS): the engine sends the registered files as an event
            pg.evaluate("() => { window.__UP = null; }")
            pg.wait_for_function("!!(window.__LISTEN && window.__LISTEN['recent-opened'])", timeout=10000)
            pg.evaluate("() => window.__LISTEN['recent-opened']({ payload: [{ id: 9, name: 'menu.mzML', size: 5 }] })")
            pg.wait_for_function("!!window.__UP", timeout=10000)
            up = pg.evaluate("window.__UP"); assert up[0] == ["menu.mzML"] and up[1] == "data" and "id=9" in up[2][0], up
        step("an entry chosen in File > Open Recent reaches the page like a drop", from_menu)
        def shortcut():
            pg.evaluate("""() => {
                window.__UP = null;
                window.__PICKS = 0;
                Object.defineProperty(window, "__PICK", { get() { window.__PICKS++; return window.__RECENT_FILES; } });
            }""")
            html = []
            pg.on("filechooser", lambda chooser: html.append(chooser))
            pg.focus("body")
            pg.keyboard.press("Control+o")
            assert not html, "Ctrl+O opened the HTML file chooser"
            pg.wait_for_function("!!window.__UP", timeout=5000)
            up = pg.evaluate("window.__UP")
            assert pg.evaluate("window.__PICKS") == 1 and up[1] == "data" and "id=7" in up[2][0], up
        step("Ctrl+O registers files through the desktop picker once", shortcut)
        def moved():                                       # an opening while the menu is open moves every entry down by one: the choice still opens the entry it names
            rows = menu()
            pg.evaluate("() => { window.__RECENT = [{ i: 0, name: 'newer.mzML', n: 1, parent: 'data', kind: 'file', opened: 1766000000, missing: false }, ...window.__RECENT.map(r => ({ ...r, i: r.i + 1 }))]; window.__UP = null; }")
            rows.nth(1).click(); pg.wait_for_function("!!window.__UP", timeout=10000)
            assert pg.evaluate("window.__RECENT_I") == 2, pg.evaluate("window.__RECENT_I")
            assert menu().first.inner_text().strip() == "newer.mzML"; pg.keyboard.press("Escape")      # and the menu follows
        step("an entry opens its own files after the list of the app changed", moved)
        def cleared():
            menu().last.click()
            pg.wait_for_function("document.getElementById('recent').hidden", timeout=10000)
        step("Clear recent empties the list and hides the button", cleared)
        def told():                                        # the engine says that the list changed (a drop, a dialog)
            pg.evaluate("r => { window.__RECENT = [r]; window.__LISTEN['recent-changed']({}); }", LIST[0]); pg.wait_for_selector("#recent", timeout=10000)
        step("the button comes back when the app notes an opening", told)
        def public():
            pg.evaluate("""() => { const run = (name, bytes) => ({ name, known: true, bytes, files: [{ path: name, url: 'x', bytes, md5: null }] });
              window.__PUBLIC = { schema: 'public-files/1', archive: 'MassIVE', id: 'MSV000999999', page: 'https://massive.ucsd.edu/', title: '', license: '', wanted: null, scan: null, saved: false, runs: [run('raw/A.raw', 5e6), run('raw/B.raw', null), run('raw/C.zip', 9e9)] };
              window.__PUBLIC_INSIDE = { ...window.__PUBLIC, inside: 'raw/C.zip', runs: [run('day/c.raw', 4e6)] };
              window.__PUBLIC_FILES = [{ id: 77, name: 'A.raw', size: 5e6 }]; window.__GIVEN = []; CartCarica.give = async (files, into) => { window.__GIVEN.push(...files.map(f => [f.name, f.size, f.type, into])); }; }""")
            pg.click("#linkpick"); pg.fill("#pl-in", "bad"); pg.keyboard.press("Enter")
            pg.wait_for_function("document.querySelector('#pl-msg').classList.contains('bad')", timeout=10000)
            pg.fill("#pl-in", "MSV000999999"); pg.keyboard.press("Enter")
            pg.wait_for_selector("#pl-list li", timeout=10000); pg.check("#pl-list li:first-child input"); pg.click("#pl-go")
            pg.wait_for_function("window.__GIVEN.length === 1", timeout=10000)
            assert pg.evaluate("window.__PUBLIC_ASKED") == [{"zip": None, "names": ["raw/A.raw"]}]
            assert pg.evaluate("window.__GIVEN[0]") == ["A.raw", 5000000, "application/x-mzlab-file;id=77", "data"], pg.evaluate("window.__GIVEN[0]")
            pg.click("#linkpick"); pg.fill("#pl-in", "MSV000999999"); pg.keyboard.press("Enter")
            pg.wait_for_selector("#pl-list li", timeout=10000); pg.check("#pl-list > li:first-child input")
            pg.click("#pl-list button"); pg.wait_for_selector("#pl-list ul li", timeout=10000); pg.check("#pl-list ul input"); pg.click("#pl-go")
            pg.wait_for_function("window.__GIVEN.length === 2", timeout=10000)
            assert pg.evaluate("window.__PUBLIC_ASKED") == [{"zip": None, "names": ["raw/A.raw"]}, {"zip": "raw/C.zip", "names": ["day/c.raw"]}]
        step("Open link: the engine of the app lists and downloads (MassIVE too), the page gets the files by number", public)
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
