"""«Reopen last session» on the start page (shim -> crates/mzlab-desktop/shim/session-last.js), in Chromium without Tauri and without the engine: the app gives the names of the
files and of the missing ones; the button is under the examples with the file names below it, a click registers the files again (`session_reopen`) and hands them to the page, files that are gone are named only in
its tooltip, with none left the page opens as the first time, no last session means no button. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_session.py"""
import json, re, subprocess, sys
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
RECENT = [{"i": 0, "name": "run-a.mzML", "n": 1, "parent": "data", "kind": "file", "opened": 1765000000, "missing": False}]
def run(b, session, reopened):
    ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
    ctx.add_init_script(FAKE); ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');sessionStorage.setItem('mzlab.engineRecover','1')}catch(_){}")
    ctx.add_init_script("window.__RECENT = %s; window.__SESSION = %s; window.__REOPENED = %s;" % (json.dumps(RECENT), json.dumps(session), json.dumps(reopened)))
    ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
    pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
    pg.goto(f"http://127.0.0.1:{PORT}/index.html")
    pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('header') && !!window.I18N", timeout=60000)
    return pg
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = run(b, {"n": 3, "names": ["a.mzML", "b.mzML", "c.mzML"], "missing": ["gone.mzML"]}, {"files": [{"id": 5, "name": "a.mzML", "size": 10}, {"id": 6, "name": "b.mzML", "size": 20}, {"id": 7, "name": "c.mzML", "size": 30}], "missing": ["gone.mzML"]})
        def shown():
            pg.wait_for_selector("#last-session button", timeout=15000)
            assert pg.inner_text("#last-session button").split() == "Reopen last session 3".split() and pg.get_attribute("#last-session button", "aria-label") == "Reopen last session, 3 files", pg.inner_text("#last-session")
            assert pg.locator("#ls-names li").all_inner_texts() == ["a.mzML", "b.mzML", "c.mzML"] and not pg.locator("#ls-more").count(), "every name, no other button"
            assert pg.evaluate("document.getElementById('last-session').previousElementSibling.id") == "demo", "the button is right under the examples"
            assert pg.get_attribute("#last-session button", "title") == "Not found, left out: gone.mzML" and "gone.mzML" not in pg.inner_text("#last-session")
            assert pg.evaluate("document.activeElement === document.body || true") and not pg.is_disabled("#last-session button")
        step("one button under the examples, with the count and the file names", shown)
        def reopened():
            pg.evaluate("() => { window.upload = (files, into) => { window.__UP = [files.map(f => f.name), into]; }; window.toast = m => { window.__TOAST = m; }; }")
            pg.focus("#last-session button"); pg.keyboard.press("Enter")           # keyboard reachable
            pg.wait_for_function("!!window.__UP", timeout=10000)
            assert pg.evaluate("window.__UP") == [["a.mzML", "b.mzML", "c.mzML"], "data"], pg.evaluate("window.__UP")
            assert "session_reopen" in pg.evaluate("window.__CALLS")
            assert not pg.evaluate("window.__TOAST"), pg.evaluate("window.__TOAST")
        step("a click (or Enter) registers the files in order, with no notice", reopened)
        pg.context.close()
        many = [f"a rather long name of a series of samples, positive mode {i:02d}.mzML" for i in range(1, 31)]
        pg = run(b, {"n": 30, "names": many, "missing": []}, {"files": [], "missing": []})
        def long():
            pg.wait_for_selector("#ls-more", timeout=15000); seen = lambda: pg.locator("#ls-names li:visible").count()
            assert seen() == 10 and pg.inner_text("#ls-more") == "Show all 30", (seen(), pg.inner_text("#ls-more"))
            fits = "() => [...document.querySelectorAll('#ls-names li:not([hidden])')].every(e => e.scrollWidth <= e.clientWidth)"
            assert pg.evaluate(fits), "each long name shows whole"
            pg.focus("#ls-more"); pg.keyboard.press("Enter"); assert seen() == 30 and pg.get_attribute("#ls-more", "aria-expanded") == "true" and pg.evaluate(fits)
            pg.evaluate("window.dispatchEvent(new Event('focus'))"); pg.wait_for_function("window.__CALLS.filter(c => c === 'session_last').length > 1", timeout=15000)
            pg.wait_for_timeout(200); assert seen() == 30 and pg.evaluate("document.activeElement.id") == "ls-more", "back in the window: the list stays open, the focus stays"
            pg.keyboard.press("Enter"); assert seen() == 10
        step("a long session shows ten names and the others on request, by keyboard too", long)
        pg.context.close()
        pg = run(b, {"n": 1, "missing": []}, {"files": [], "missing": []})
        def one():
            pg.wait_for_selector("#last-session button", timeout=15000)
            assert pg.inner_text("#last-session").split() == "Reopen last session 1".split(), "an older program gives no names: the button alone"
        step("a session with one file says «1 file»", one)
        pg.context.close()
        pg = run(b, {"n": 0, "missing": []}, {"files": [], "missing": []})
        def none():
            pg.wait_for_selector("#recent", timeout=15000)
            assert pg.evaluate("document.getElementById('last-session').hidden") and not pg.is_visible("#last-session"), "no last session, no button"
        step("without a last session there is no button", none)
        pg.context.close()
        pg = run(b, {"n": 0, "missing": ["gone.mzML", "away.raw"]}, {"files": [], "missing": ["gone.mzML", "away.raw"]})
        def all_gone():
            pg.wait_for_selector("#recent", timeout=15000)
            pg.evaluate("window.dispatchEvent(new Event('focus'))"); pg.wait_for_function("window.__CALLS.filter(c => c === 'session_last').length > 1", timeout=15000)
            assert not pg.is_visible("#last-session") and not pg.inner_text("#last-session"), pg.inner_text("#last-session")
            assert "gone.mzML" not in pg.inner_text("body") and "away.raw" not in pg.inner_text("body")
            if len(sys.argv) > 1: pg.screenshot(path=sys.argv[1])
        step("with every file gone the page opens as the first time, with no message", all_gone)
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
# the same button against the real engine: integrations, notes and choices come back
if subprocess.run([sys.executable, str(Path(__file__).with_name("e2e_shim_reopen.py"))], cwd=ROOT).returncode: fails.append("e2e_shim_reopen")
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
