"""The keys of the macOS menu on Linux (no menu bar there), in Chromium without Tauri and without the engine: the shim asks the app for the list (`menu_keys`, here the golden of
the Rust table test, `menu_keys.json`) and binds it: Ctrl+1 / Ctrl+2 / Ctrl+3 change the view, Ctrl+, opens Settings, F11 toggles full screen and the header gives back the room of the window
buttons, Ctrl+W and Ctrl+Q close the window through the close questions, also with the keyboard in the chemical editor; a key typed with Alt, or already used by the page, runs nothing.
The shortcuts help lists the app keys once each with the modifier of the system (`help_keys`: Ctrl here, ⌘ with the macOS golden `help_keys_mac.json`). On macOS the page tells the
menu bar which entries the open files allow (`menu_ids`, `menu_state`) and runs the commands it sends (`cmd.<id>`). Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_keys.py"""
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
KEYS = json.loads((Path(__file__).with_name("menu_keys.json")).read_text())
MAC = json.loads((Path(__file__).with_name("help_keys_mac.json")).read_text())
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
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        ctx = b.new_context(user_agent="Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
        ctx.add_init_script("window.__MENU_KEYS = %s; window.__HELP_KEYS = %s;" % (json.dumps(KEYS), json.dumps(KEYS))); ctx.add_init_script(FAKE)
        # no engine here: without these the page reloads itself once to isolate and once to recover the engine (engine-recupera.js), at any moment of the steps
        ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');sessionStorage.setItem('mzlab.engineRecover','1')}catch(_){}")
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
        pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
        pg.goto(f"http://127.0.0.1:{PORT}/index.html")
        pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('#np-set') && !!document.querySelector('#win-ctl')", timeout=60000)
        pg.evaluate("() => { window.__SET = 0; document.querySelector('#np-set').addEventListener('click', () => { window.__SET++; }); }")
        pg.focus("body")
        view = lambda: pg.evaluate("S.view")
        def views():
            pg.keyboard.press("Control+2"); pg.wait_for_function("S.view === 'flow'", timeout=10000)
            pg.keyboard.press("Control+3"); pg.wait_for_function("S.view === 'draw'", timeout=10000)
            pg.keyboard.press("Control+1"); pg.wait_for_function("S.view === 'data'", timeout=10000)
        step("Ctrl+1, Ctrl+2 and Ctrl+3 switch Data, Flow and Drawing", views)
        def settings():
            pg.keyboard.press("Control+,"); pg.wait_for_function("window.__SET === 1", timeout=10000)
        step("Ctrl+, opens Settings", settings)
        def editor():
            pg.keyboard.press("Escape"); pg.keyboard.press("Control+3"); pg.wait_for_function("S.view === 'draw'", timeout=10000)
            pg.wait_for_function("!!(document.querySelector('#kframe') && document.querySelector('#kframe').contentWindow.ketcher)", timeout=60000)
            pg.evaluate("document.querySelector('#kframe').focus()")
            pg.keyboard.press("Control+1"); pg.wait_for_function("S.view === 'data'", timeout=10000)
        step("with the keyboard in the chemical editor Ctrl+1 still answers", editor)
        def alt():
            pg.keyboard.press("Alt+Control+3"); lib.frames(pg, 10)
            assert view() == "data", "a key with Alt must run nothing"
        step("a key with Alt runs nothing", alt)
        def fullscreen():
            pg.keyboard.press("F11"); pg.wait_for_function("window.__FS === true && document.documentElement.classList.contains('desk-fs')", timeout=10000)
            assert pg.evaluate("getComputedStyle(document.querySelector('#win-ctl')).display") == "none", "the window buttons stay in full screen"
            pg.keyboard.press("F11"); pg.wait_for_function("window.__FS === false && !document.documentElement.classList.contains('desk-fs')", timeout=10000)
            assert pg.evaluate("getComputedStyle(document.querySelector('#win-ctl')).display") != "none"
        step("F11 toggles full screen and the header gives the window buttons' room back", fullscreen)
        def close():
            pg.keyboard.press("Control+w"); pg.wait_for_function("window.__CLOSED === 1", timeout=10000)
            pg.keyboard.press("Control+q"); pg.wait_for_function("window.__CLOSED === 2", timeout=10000)
        step("Ctrl+W and Ctrl+Q close the window", close)
        def help_focus(target):
            m = ctx.new_page()
            try:
                m.add_init_script("window.__MENU_IDS = ['cmd.keys'];")
                m.goto(f"http://127.0.0.1:{PORT}/index.html")
                m.wait_for_function("window.__MENU_STATE?.['cmd.keys'] === true", timeout=60000)
                m.focus("#win-cls")
                m.evaluate("() => { window.__HELP_KEYS = new Promise(resolve => { window.reply = resolve; }); }")
                show = "window.__LISTEN['menu-action']({ payload: 'cmd.keys' })"
                m.evaluate(show)
                m.wait_for_selector("#scorc-x:focus", timeout=10000)
                if target == "scorc-altri":
                    m.keyboard.press("Shift+Tab")
                elif target == "win-cls":
                    m.keyboard.press("Escape")
                m.wait_for_selector(f"#{target}:focus", timeout=5000)
                m.evaluate("window.reply(window.__MENU_KEYS)")
                lib.frames(m, 2)
                assert m.evaluate("document.activeElement.id") == target, target
                if target != "win-cls":
                    assert m.locator("#scorc-app").count() == 1
                    m.keyboard.press("Escape")
                m.wait_for_selector("#win-cls:focus", timeout=5000)
                m.evaluate(show)
                m.wait_for_selector("#scorc-app", timeout=5000)
                assert m.evaluate("document.activeElement.id") == "scorc-x"
                assert m.evaluate("window.__CALLS.filter(c => c === 'help_keys').length") == 1
            finally:
                m.close()
        for target in ("scorc-x", "scorc-altri", "win-cls"):
            step(f"desktop shortcuts keep focus on {target} when keys arrive", lambda: help_focus(target))
        def rows(pg):
            pg.evaluate("SCORCIATOIE.apri()"); pg.wait_for_function("!!document.querySelector('#scorc-app')", timeout=10000)
            out = pg.evaluate("[...document.querySelectorAll('#scorc-app li')].map(li => [li.querySelector('.sc-n').textContent, li.querySelector('kbd').textContent])")
            pg.evaluate("document.querySelector('#scorc').close()")
            return out
        def help_linux():
            got = rows(pg)
            assert len(got) == len(KEYS) and len({k for _, k in got}) == len(got), got
            assert ["Open folder", "Ctrl+Shift+O"] in got and ["Quit", "Ctrl+Q"] in got and not any("⌘" in k for _, k in got), got
        step("the shortcuts help lists each app key once with Ctrl", help_linux)
        def help_mac():
            m = ctx.new_page(); m.add_init_script("window.__HELP_KEYS = %s;" % json.dumps(MAC))
            m.goto(f"http://127.0.0.1:{PORT}/index.html"); m.wait_for_function("window.MZLAB_DESKTOP === true && !!window.SCORCIATOIE", timeout=60000)
            got = rows(m)
            assert len(got) == len(MAC), got
            assert ["Open folder", "⇧⌘O"] in got and ["Full screen", "⌃⌘F"] in got and ["Quit", "⌘Q"] in got and not any("Ctrl" in k for _, k in got), got
            m.close()
        step("on macOS the same help shows ⌘", help_mac)
        def menu_state():
            m = ctx.new_page(); ids = ["cmd.xic", "cmd.compare", "cmd.keys", "cmd.ptable", "file.closeall", "file.export", "view.sidebar"]
            m.add_init_script("window.__MENU_IDS = %s;" % json.dumps(ids))
            m.goto(f"http://127.0.0.1:{PORT}/index.html")
            m.wait_for_function("!!window.__MENU_STATE && window.__MENU_STATE['cmd.keys'] === true", timeout=60000)
            st = m.evaluate("window.__MENU_STATE")
            assert st["cmd.ptable"] and not any(st[k] for k in ("cmd.xic", "cmd.compare", "file.closeall", "file.export", "view.sidebar")), st
            # Once startup completes, Data accepts the sidebar command even with no files.
            m.evaluate("window.qqReady = true")
            m.wait_for_function("window.__MENU_STATE['view.sidebar'] === true", timeout=5000)
            toggle = m.locator("#sb-toggle")
            before = toggle.get_attribute("aria-pressed")
            m.evaluate("window.__LISTEN['menu-action']({ payload: 'view.sidebar' })")
            m.wait_for_function("v => document.querySelector('#sb-toggle').getAttribute('aria-pressed') !== v", arg=before, timeout=5000)
            m.evaluate("window.__LISTEN['menu-action']({ payload: 'view.sidebar' })")
            m.evaluate("E.files.push({ k: 0, name: 'a', vis: true }); BARRA.syncMode()")      # a file of the list, no engine: only the entry that asks the list
            m.wait_for_function("window.__MENU_STATE['file.closeall'] === true", timeout=10000)
            m.evaluate("E.files.length = 0; document.documentElement.dispatchEvent(new MouseEvent('mouseleave'))")
            m.wait_for_function("window.__MENU_STATE['file.closeall'] === false", timeout=10000)
            m.evaluate("window.__LISTEN['menu-action']({ payload: 'cmd.keys' })"); m.wait_for_function("document.querySelector('#scorc')?.open", timeout=10000)
            m.close()
        step("the menu bar of macOS: entries without files are grey, a command runs", menu_state)
        def close_files():
            pg.evaluate("window.__RM = 0; window.removeAllFiles = () => { window.__RM++; }; window.__LISTEN['menu-action']({ payload: 'file.closeall' })")
            pg.wait_for_function("window.__RM === 1", timeout=10000)
        step("Close All Files takes away the files, not the panels", close_files)
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
