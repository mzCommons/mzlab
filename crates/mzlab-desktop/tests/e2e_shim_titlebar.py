"""The header is the title bar, in Chromium without Tauri and without the engine: a press on any part of the header that is not a control (the free space of the tab strip and of the
toolbar included, the first second after the start included) asks the window to drag, a press on a control, a menu or a window button does not, a double click zooms, and in full screen
neither happens. On Windows the header also tells the app where its maximise button is, in physical pixels, plays back hover, press and click, asks for the system menu and dims while
the window is not active (caption.js; the window of the app itself is checked on CI by e2e_smoke.py). On macOS it tells the app on which line its controls are (mac-lights.js). Windows and macOS user agents, wide and narrow window. Dragging itself needs a real pointer in the real window (macOS, Windows): this checks what the header asks of the window. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_titlebar.py"""
import re, sys, threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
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
PORT = 8866
page = ThreadingHTTPServer(("127.0.0.1", PORT), partial(Quiet, directory=str(DIST)))
threading.Thread(target=page.serve_forever, daemon=True).start()
FAKE = (Path(__file__).with_name("fake_tauri.js")).read_text().replace("__LR_PICK__", "[]")
# the fake window answers like the real one and writes down what the header asked of it
RECORD = """(() => { const g = window.__TAURI__.window.getCurrentWindow; window.__WIN = [];
  window.__TAURI__.window.getCurrentWindow = () => ({ ...g(), startDragging: async () => { window.__WIN.push('drag'); }, toggleMaximize: async () => { window.__WIN.push('zoom'); },
    isMaximized: async () => false, minimize: async () => {}, onResized: () => {} }); })();"""
# every point along the line of an element: what is there, and is it a control (a button, a menu...) or free space
SCAN = """(sel) => { const e = document.querySelector(sel).getBoundingClientRect(), y = e.top + e.height / 2, out = [];
  for (let x = Math.ceil(e.left) + 1; x < e.right - 1; x += 5) { const t = document.elementFromPoint(x, y);
    out.push([x, y, !!(t && t.closest('button,a,input,select,textarea,label,summary,[role=button],[role=tab],[role=menu],#win-ctl'))]); } return out; }"""
CTL_AT = "([x, y]) => { const t = document.elementFromPoint(x, y); return !!(t && t.closest('button,a,input,select,textarea,label,summary,[role=button],[role=tab],[role=menu],#win-ctl')); }"
# the steps press every button of the header, «Full screen» too, an odd or even number of times: full screen is not entered here (there the header rightly neither drags nor zooms: last step)
NO_FULL = "Element.prototype.requestFullscreen = async () => {};"
# what the header was doing when a check failed: the mode, the place of the bar and what is under the point
WHY = """([x, y]) => { const t = document.elementFromPoint(x, y), r = document.querySelector('#stbar').getBoundingClientRect();
  return JSON.stringify({ at: [x, y], under: t && t.outerHTML.slice(0, 80), bar: [r.left, r.top, r.width, r.height], full: !!document.fullscreenElement, cls: document.documentElement.className, hit: window.__HIT, win: window.__WIN }); }"""
HITS = "window.__HIT = []; for (const n of ['mousedown', 'dblclick']) document.addEventListener(n, e => window.__HIT.push([n, e.detail, e.target.id || e.target.tagName]), true);"
UA = {"windows": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36",
      "mac": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/120 Safari/537.36"}
# the calls of caption.js, with their arguments
ASKED = """(() => { const f = window.__TAURI__.core.invoke; window.__CAP = [];
  window.__TAURI__.core.invoke = async (cmd, a) => { if (/^caption_/.test(cmd)) { window.__CAP.push([cmd, a]); return null; } return f(cmd, a); }; })();"""
START = "try{sessionStorage.setItem('mzlab.coiReload','1');sessionStorage.setItem('mzlab.engineRecover','1')}catch(_){}"


def caption(b, scale):
    """caption.js in a Windows page at one display scale."""
    ctx = b.new_context(user_agent=UA["windows"], viewport={"width": 1280, "height": 800}, device_scale_factor=scale, reduced_motion="reduce")
    for js in (FAKE, RECORD, NO_FULL, ASKED, START): ctx.add_init_script(js)
    ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
    pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
    pg.goto(f"http://127.0.0.1:{PORT}/index.html")
    pg.wait_for_function("!!(window.__LISTEN && window.__LISTEN.caption) && !!document.getElementById('avvio-errore')", timeout=60000)
    tag = f"windows {int(scale * 100)} %: "
    said = "window.__CAP.filter(c => c[0] === 'caption_place').map(c => c[1].spot)"
    here = "(() => { const r = document.getElementById('win-max').getBoundingClientRect(), k = devicePixelRatio; return { x: Math.round(r.left * k), y: Math.round(r.top * k), w: Math.round(r.width * k), h: Math.round(r.height * k) }; })()"
    follows = f"JSON.stringify({said}.at(-1)) === JSON.stringify({here})"
    def tell(word): pg.evaluate("w => window.__LISTEN.caption({ payload: w })", word)
    def place():
        lib.wait_for_js(pg, follows)
        got = pg.evaluate(here)
        assert (got["w"], got["h"]) == (round(46 * scale), round(32 * scale)), got
        for w in (900, 620, 1400): pg.set_viewport_size({"width": w, "height": 800}); lib.wait_for_js(pg, follows)
        pg.evaluate("document.body.insertAdjacentHTML('afterbegin', '<div id=pushes style=height:40px></div>')"); lib.wait_for_js(pg, follows)
        pg.evaluate("document.getElementById('pushes').remove()"); lib.wait_for_js(pg, follows)
    step(tag + "the app is told where the maximise button is, in physical pixels, and again when it moves", place)
    def covered():
        pg.evaluate("document.body.insertAdjacentHTML('beforeend', '<dialog id=over style=\"width:100vw;height:100vh;max-width:none;max-height:none;margin:0;padding:0\">x</dialog>'); document.getElementById('over').showModal()")
        lib.wait_for_js(pg, said + ".at(-1) === null")
        pg.evaluate("document.getElementById('over').close()"); lib.wait_for_js(pg, follows)
        pg.evaluate("document.getElementById('over').remove(); document.documentElement.classList.add('desk-fs')"); lib.wait_for_js(pg, said + ".at(-1) === null")
        pg.evaluate("document.documentElement.classList.remove('desk-fs')"); lib.wait_for_js(pg, follows)
    step(tag + "under a dialog or in full screen the app takes its window off the button", covered)
    def mouse():
        bg = "getComputedStyle(document.getElementById('win-max')).backgroundColor"
        rest = pg.evaluate(bg); tell("over"); hot = pg.evaluate(bg); tell("down"); press = pg.evaluate(bg)
        assert len({rest, hot, press}) == 3, (rest, hot, press)
        pg.evaluate("window.__WIN.length = 0"); tell("click"); tell("out")
        assert pg.evaluate("window.__WIN") == ["zoom"] and pg.evaluate(bg) == rest, (pg.evaluate("window.__WIN"), pg.evaluate(bg))
    step(tag + "hover, press and click of the app's window reach the button", mouse)
    def menu():
        pg.evaluate("document.getElementById('stbar').innerHTML = '<button>Files</button>'")
        pts = pg.evaluate(SCAN, "#stbar"); free = next(q for q in reversed(pts) if not q[2]); ctl = next(q for q in pts if q[2])
        menus = "window.__CAP.filter(c => c[0] === 'caption_menu').map(c => c[1].pointer)"
        pg.mouse.click(ctl[0], ctl[1], button="right"); assert pg.evaluate(menus) == [], "a right click on a control is the control's"
        pg.mouse.click(free[0], free[1], button="right"); assert pg.evaluate(menus) == [True], pg.evaluate(menus)
        pg.keyboard.press("Alt+Space"); assert pg.evaluate(menus) == [True, False], pg.evaluate(menus)
    step(tag + "right click on free space and Alt+Space ask for the system menu", menu)
    def idle():
        op = "[...document.querySelectorAll('#np-set, #win-cls')].map(e => +getComputedStyle(e).opacity)"
        tell("idle"); assert pg.evaluate(op) == [0.6, 0.6], pg.evaluate(op)
        pg.emulate_media(forced_colors="active"); lib.wait_for_js(pg, op + ".every(v => v === 1)")
        tell("over"); a = pg.evaluate("[...document.querySelectorAll('#win-min, #win-max')].map(e => getComputedStyle(e).backgroundColor)"); assert a[0] != a[1], ("no hover in forced colours", a)
        tell("out"); pg.emulate_media(forced_colors="none"); tell("active"); lib.wait_for_js(pg, op + ".every(v => v === 1)")
    step(tag + "the bar dims while the window is not active, not in forced colours", idle)
    ctx.close()


def lights(b):
    """mac-lights.js in a macOS page: the app is told the line of the header's controls, again when the header changes, and the header starts after the lights."""
    ctx = b.new_context(user_agent=UA["mac"], viewport={"width": 1440, "height": 800}, reduced_motion="reduce")
    told = """(() => { const f = window.__TAURI__.core.invoke; window.__LIGHTS = [];
      window.__TAURI__.core.invoke = async (cmd, a) => { if (cmd === "mac_lights") { window.__LIGHTS.push(a.y); return 84 * 1440 / innerWidth; } return f(cmd, a); }; })();"""
    for js in (FAKE, RECORD, NO_FULL, told, START): ctx.add_init_script(js)
    ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
    pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
    pg.goto(f"http://127.0.0.1:{PORT}/index.html")
    pg.wait_for_function("!!(window.__LIGHTS && window.__LIGHTS.length) && !!document.getElementById('avvio-errore')", timeout=60000)
    mid = "(s => { const h = document.querySelector('header').getBoundingClientRect(), r = document.querySelector(s).getBoundingClientRect(); return r.top + r.height / 2 - h.top; })('#sb-toggle')"
    same = f"Math.abs(window.__LIGHTS.at(-1) - {mid}) < 0.6"
    def follows():
        lib.wait_for_js(pg, same); usual = pg.evaluate(mid)
        assert 10 < usual < 40, usual
        pg.evaluate("document.querySelector('header').style.paddingTop = '40px'"); lib.wait_for_js(pg, f"{mid} > {usual} + 15 && {same}")
        pg.evaluate("document.querySelector('header').style.paddingTop = ''"); lib.wait_for_js(pg, same)
        # larger text: another height of the controls
        pg.evaluate("document.querySelector('#sb-toggle').style.height = '64px'"); lib.wait_for_js(pg, f"{mid} > {usual} + 5 && {same}")
        pg.evaluate("document.querySelector('#sb-toggle').style.height = ''"); lib.wait_for_js(pg, same)
    step("mac: the lights are asked onto the line of the controls, again when the header changes", follows)
    def room():
        left = "document.querySelector('#sb-toggle').getBoundingClientRect().left"
        assert pg.evaluate(left) == 116, pg.evaluate(left)
        # half the width: the page at a zoom of 200 %, where the lights take half the CSS pixels; twice the width: at 50 %
        for width, want in ((720, 200), (2880, 74)):
            pg.set_viewport_size({"width": width, "height": 800}); lib.wait_for_js(pg, f"{left} === {want}")
        pg.set_viewport_size({"width": 1440, "height": 800}); lib.wait_for_js(pg, f"{left} === 116")
    step("mac: the header starts after the lights at every zoom", room)
    def still():
        pg.wait_for_timeout(500); n = pg.evaluate("window.__LIGHTS.length"); pg.wait_for_timeout(700)
        assert pg.evaluate("window.__LIGHTS.length") == n, "the app is told again and again with nothing changed"
        pg.evaluate("document.documentElement.classList.add('desk-fs'); document.querySelector('header').style.paddingTop = '40px'"); pg.wait_for_timeout(300)
        assert pg.evaluate("window.__LIGHTS.length") == n, "in full screen the lights are the system's"
        pg.evaluate("document.documentElement.classList.remove('desk-fs')"); lib.wait_for_js(pg, f"window.__LIGHTS.length > {n} && {same}")
    step("mac: nothing is asked while nothing changes nor in full screen, and again after it", still)
    ctx.close()


try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        for scale in (1, 1.5, 2): caption(b, scale)
        lights(b)
        for system, ua in UA.items():
            for width in (1440, 700):
                # no cross-fade of the theme: the steps press that button too, and while it fades every press lands on <html>
                ctx = b.new_context(user_agent=ua, viewport={"width": width, "height": 800}, reduced_motion="reduce")
                ctx.add_init_script(FAKE); ctx.add_init_script(RECORD); ctx.add_init_script(NO_FULL); ctx.add_init_script(HITS)
                ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');sessionStorage.setItem('mzlab.engineRecover','1')}catch(_){}")
                ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
                pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
                pg.goto(f"http://127.0.0.1:{PORT}/index.html")
                pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('header')", timeout=60000)
                pg.wait_for_function("!!document.getElementById('avvio-errore')", timeout=60000)          # no engine here: its notice comes above the header and moves it down, so only then its points stay put
                # the toolbar is empty without the engine: give it controls and a free gap, as in the app
                pg.evaluate("document.getElementById('stbar').innerHTML = '<button>Files</button><button>Libraries</button><span style=\"width:40px\"></span><button>Search</button>'")
                tag = f"{system} {width}px: "
                def points(sel, control, system=system):
                    for x, y, is_ctl in pg.evaluate(SCAN, sel):
                        if is_ctl != control: continue
                        if pg.evaluate(CTL_AT, [x, y]) != control: continue                     # a click on a button can change the page (Data / Drawing): look again just before
                        pg.evaluate("window.__WIN.length = 0"); pg.mouse.click(x, y)
                        got = pg.evaluate("window.__WIN.slice()")
                        assert (got == []) == control, f"{sel} at {x},{y}: control={control}, the window was asked for {got}"
                for sel in ("#stbar", "#nav", "header"):
                    step(tag + f"free space of {sel} drags, controls keep their click", partial(lambda s: (points(s, False), points(s, True)), sel))
                def double():
                    x, y, _ = next(q for q in pg.evaluate(SCAN, "#stbar") if not q[2])
                    pg.evaluate("window.__WIN.length = window.__HIT.length = 0"); pg.mouse.dblclick(x, y)
                    assert "zoom" in pg.evaluate("window.__WIN"), "a double click on free space must zoom: " + pg.evaluate(WHY, [x, y])
                    bx, by, _ = next(q for q in pg.evaluate(SCAN, "#stbar") if q[2])
                    pg.evaluate("window.__WIN.length = 0"); pg.mouse.dblclick(bx, by)
                    assert "zoom" not in pg.evaluate("window.__WIN"), "a double click on a button must not zoom"
                step(tag + "double click on free space zooms, not on a button", double)
                def fullscreen():
                    pg.evaluate("document.documentElement.classList.add('desk-fs')")
                    x, y, _ = next(q for q in pg.evaluate(SCAN, "#stbar") if not q[2])
                    pg.evaluate("window.__WIN.length = 0"); pg.mouse.click(x, y); pg.mouse.dblclick(x, y)
                    assert pg.evaluate("window.__WIN") == [], "in full screen the header is no title bar"
                step(tag + "in full screen the header neither drags nor zooms", fullscreen)
                ctx.close()
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
