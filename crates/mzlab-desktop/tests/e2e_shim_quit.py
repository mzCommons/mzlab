"""Quitting the app with a job running (shim -> mzlab/web/quit-jobs.js), in Chromium without Tauri and without the engine: the `quit-jobs` event of the app opens the question
with the jobs in words, «Keep working» (the default, Esc too) sends nothing, «Quit» tells the engine (`quit_jobs_ok`) and closes the window. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_quit.py"""
import re, sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import threading
from playwright.sync_api import expect, sync_playwright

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
FIRE = "what => { window.__LISTEN['quit-jobs']({ payload: { what } }); }"      # not awaited: the listener answers only when the box is closed
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
        ctx.add_init_script(FAKE); ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');sessionStorage.setItem('mzlab.engineRecover','1')}catch(_){}")
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
        pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
        pg.goto(f"http://127.0.0.1:{PORT}/index.html")
        pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('header') && !!window.I18N", timeout=60000)
        def listening(): pg.wait_for_function("!!(window.__LISTEN && window.__LISTEN['quit-jobs'])", timeout=30000)
        step("the shim registers the quit-jobs listener", listening)
        def keep():
            pg.evaluate(FIRE, "2 conversions, 1 index build")
            pg.wait_for_selector("#quit-jobs", timeout=10000)
            assert "2 conversions, 1 index build" in pg.inner_text("#quit-jobs"), pg.inner_text("#quit-jobs")
            assert "Keep working" in pg.inner_text("#quit-jobs") and "Quit" in pg.inner_text("#quit-jobs")
            assert pg.evaluate("document.activeElement.textContent") == "Keep working", "the safe choice must be the default"
            pg.keyboard.press("Escape"); pg.wait_for_selector("#quit-jobs", state="detached", timeout=5000)
            assert "quit_jobs_ok" not in pg.evaluate("window.__CALLS") and not pg.evaluate("window.__CLOSED"), "Keep working must send nothing and keep the window"
        step("the question names the jobs, Keep working is the default and does nothing", keep)
        def over(opener):
            pg.focus(opener, timeout=5000)
            pg.evaluate(FIRE, "1 conversion")
            alert = pg.get_by_role("alertdialog").filter(has=pg.get_by_role("button", name="Keep working"))
            expect(alert).to_have_accessible_name("A job is still running")
            expect(alert).to_have_accessible_description(re.compile("Still running: 1 conversion"))
            expect(alert.get_by_role("button", name="Keep working")).to_be_focused()
            pg.keyboard.press("Escape")
            expect(pg.locator("#quit-jobs")).to_have_count(0)
            expect(pg.locator(opener)).to_be_focused()
            assert "quit_jobs_ok" not in pg.evaluate("window.__CALLS") and not pg.evaluate("window.__CLOSED")
            pg.keyboard.press("Escape")
        def shortcuts():
            pg.evaluate("window.__HELP_KEYS = [{id:'std.quit',combo:'Ctrl+Q'}]; SCORCIATOIE.apri()")
            pg.wait_for_selector("#scorc-app", timeout=5000)
            over("#scorc-altri")
        step("the job question takes focus above Shortcuts and returns it on Escape", shortcuts)
        def drawing():
            pg.evaluate("""async () => {
                const draw = await import('./static/disegno-pulito.js');
                draw.mount({K: () => ({editor: {struct: () => ({isBlank: () => false})}, getKet: () => '{}'})});
                void draw.confirmDiscard('new');
            }""")
            over("#draw-unsaved #mm-no")
        step("the job question keeps its own name and description above an unsaved drawing", drawing)
        def quit_now():
            pg.evaluate(FIRE, "1 flow run"); pg.wait_for_selector("#quit-jobs", timeout=10000)
            pg.click("#quit-jobs button:has-text('Quit')")
            pg.wait_for_function("window.__CLOSED === 1", timeout=10000)
            calls = pg.evaluate("window.__CALLS"); assert "quit_jobs_ok" in calls, calls
            assert pg.query_selector("#quit-jobs") is None, "the box stays after the answer"
        step("Quit tells the engine and closes the window", quit_now)
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
