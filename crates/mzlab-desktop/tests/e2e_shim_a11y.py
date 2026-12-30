"""The app follows the system's accessibility settings, in Chromium without Tauri and without the engine: with the app's own choice untouched the page takes high contrast from
`prefers-contrast: more` and `forced-colors`, the app's switch stays an override (off stays off), `prefers-reduced-motion` is followed; the window buttons are named from lang/ keys,
come in the Tab order after the header controls with a visible focus ring, keep a border in forced colours, and axe finds nothing serious on them. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_a11y.py"""
import re, sys, threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import lib  # noqa: F401,E402  (its wait_for_function polls: the page CSP forbids eval)
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
AXE = lib.axe_path()
if not AXE:
    print("FAIL axe-core not available (pip install axe-playwright-python)"); sys.exit(1)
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
HC = "document.documentElement.hasAttribute('data-a11y-bg')"
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        ctx = b.new_context(user_agent="Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120 Safari/537.36")
        ctx.add_init_script(FAKE)
        ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');sessionStorage.setItem('mzlab.engineRecover','1')}catch(_){}")      # no engine: no recovery reloads
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), lambda r: r.fulfill(status=404, body="{}"))
        pg = ctx.new_page(); pg.on("pageerror", lambda e: steps.append(("pageerror", "FAIL " + str(e)[:200])))
        pg.goto(f"http://127.0.0.1:{PORT}/index.html")
        pg.wait_for_function("window.MZLAB_DESKTOP === true && !!document.querySelector('#win-ctl') && !!window.QA11Y", timeout=60000)
        def system_contrast():
            pg.evaluate("localStorage.removeItem(NOMI.KEY('a11y'))"); pg.evaluate("QA11Y.apply(QA11Y.read())")
            assert not pg.evaluate(HC), "no system request, nothing chosen: normal contrast"
            pg.emulate_media(contrast="more"); lib.wait_for_js(pg, HC)
            pg.emulate_media(contrast="no-preference"); lib.wait_for_js(pg, "!" + HC)
            pg.emulate_media(forced_colors="active"); lib.wait_for_js(pg, HC)
        step("untouched, the app takes high contrast from the system (more contrast, forced colours) and follows it live", system_contrast)
        def override():
            pg.emulate_media(contrast="more", forced_colors="none"); lib.wait_for_js(pg, HC)
            pg.evaluate("QA11Y.write({ bg: '' })")
            assert not pg.evaluate(HC), "switched off on purpose: the app's choice wins over the system"
            pg.evaluate("QA11Y.write({ bg: 'hc' })"); pg.emulate_media(contrast="no-preference")
            assert pg.evaluate(HC), "switched on on purpose: it stays on"
            pg.evaluate("QA11Y.write({})")                      # «Reset»: back to following the system
            assert not pg.evaluate(HC)
        step("the app's contrast switch is an override: off stays off, on stays on, reset follows the system again", override)
        def motion():
            pg.emulate_media(reduced_motion="reduce"); lib.wait_for_js(pg, "document.documentElement.hasAttribute('data-a11y-reduce')")
            pg.emulate_media(reduced_motion="no-preference"); lib.wait_for_js(pg, "!document.documentElement.hasAttribute('data-a11y-reduce')")
        step("reduced motion follows the system", motion)
        def names():
            got = pg.evaluate("[...document.querySelectorAll('#win-ctl button')].map(b => b.getAttribute('aria-label'))")
            assert got == ["Minimize", "Maximize", "Close"], got
            assert pg.evaluate("document.querySelector('#win-ctl').getAttribute('aria-label')") == "Window"
            assert pg.evaluate("I18N.t('win.min')") == "Minimize" and pg.evaluate("I18N.t('win.restore')") == "Restore", "the names come from lang/ keys"
        step("the window buttons are named from lang/ keys", names)
        def tab_order():
            pg.evaluate("document.querySelector('#win-ctl').previousElementSibling && 0")
            pg.focus("#win-min"); pg.keyboard.press("Tab")
            assert pg.evaluate("document.activeElement.id") == "win-max"
            pg.keyboard.press("Tab"); assert pg.evaluate("document.activeElement.id") == "win-cls"
            pg.keyboard.press("Shift+Tab"); pg.keyboard.press("Shift+Tab"); assert pg.evaluate("document.activeElement.id") == "win-min"
            ring = pg.evaluate("(() => { const s = getComputedStyle(document.activeElement); return [s.outlineStyle, parseFloat(s.outlineWidth)]; })()")
            assert ring[0] != "none" and ring[1] >= 2, ring
            pg.keyboard.press("Shift+Tab"); assert pg.evaluate("document.activeElement.closest('#win-ctl')") is None, "Shift+Tab leaves the group to the header controls"
        step("the window buttons are in the Tab order, one after the other, with a visible focus ring", tab_order)
        def forced():
            # A late system change would reapply the saved text scale during big_text.
            pg.emulate_media(forced_colors="active"); lib.wait_for_js(pg, HC)
            w = pg.evaluate("getComputedStyle(document.querySelector('#win-min')).borderTopWidth")
            assert w == "1px", w
            pg.emulate_media(forced_colors="none"); lib.wait_for_js(pg, "!" + HC)
        step("in forced colours the window buttons keep a border", forced)
        def big_text():           # 200 % text (Windows text scaling) at half a laptop screen: the header keeps the window buttons inside the window
            pg.set_viewport_size({"width": 640, "height": 800})
            fs = "parseFloat(getComputedStyle(document.querySelector('header button, header a, header select, header span')).fontSize)"
            pg.evaluate("QA11Y.write({})"); base = pg.evaluate(fs)
            pg.evaluate("document.documentElement.style.setProperty('--tz', String(2 * window.QTZ))"); lib.frames(pg, 5)      # the page's own text scale (--tz) doubled, as Windows text scaling at 200 % does
            assert abs(pg.evaluate(fs) / base - 2) < 0.15, (base, pg.evaluate(fs))
            r = pg.evaluate("[...document.querySelectorAll('#win-ctl button')].map(b => { const r = b.getBoundingClientRect(); return [r.left, r.right, r.top, r.bottom, innerWidth]; })")
            assert all(0 <= l and rt <= w + 0.5 and t >= 0 and bt > t for l, rt, t, bt, w in r), r
            pg.evaluate("document.documentElement.style.removeProperty('--tz'); QA11Y.write({})"); pg.set_viewport_size({"width": 1280, "height": 800})
        step("at 200 % text and half a screen the window buttons stay inside the window", big_text)
        def axe():
            pg.add_script_tag(path=AXE)
            bad = pg.evaluate("""() => axe.run(document.querySelector('#win-ctl'), {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})
              .then(r => r.violations.map(v => [v.id, v.impact, v.nodes.length]))""")
            assert not bad, bad
        step("axe finds nothing on the window buttons", axe)
        b.close()
finally:
    page.shutdown()
for n, s in steps: print("  ", (n, s))
fails = [n for n, s in steps if s != "ok"]
print("PASS" if not fails else "FAIL: " + ", ".join(fails)); sys.exit(1 if fails else 0)
