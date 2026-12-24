"""Public pages (home, download, community; tools/build_public.py): every page opens with no script error and no request outside the site, the nav and the buttons
are reachable by keyboard and 44 px tall, nothing scrolls sideways from phone to desktop (tablet in both orientations), the download page marks the card of the visitor's
system (Windows, Mac, Linux, iPad) and shows every card without the script, axe (WCAG 2.2 AA) is clean in light and dark.
Builds the pages by itself into a temporary folder: no site build needed."""
# covers: docs/public/public.css, docs/public/public.js, tools/build_public.py
import functools, http.server, sys, os, tempfile, threading
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import build_public  # noqa: E402
from playwright.sync_api import sync_playwright  # noqa: E402

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))

def axe_js():
    p = os.environ.get("AXE_JS")
    if p and os.path.exists(p): return p
    try:
        import axe_playwright_python
        q = os.path.join(os.path.dirname(axe_playwright_python.__file__), "axe.min.js")
        return q if os.path.exists(q) else None
    except ImportError:
        return None

tmp = Path(tempfile.mkdtemp(prefix="public_site_"))
site = tmp / "site"
(site / "static").mkdir(parents=True)
for n in ("app-icon.svg", "logo-64.png", "anteprima.png"): (site / "static" / n).write_bytes((ROOT / "mzlab" / "web" / n).read_bytes())
assert build_public.build(site) == []
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a, **k): pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(site)))
threading.Thread(target=srv.serve_forever, daemon=True).start()
BASE = f"http://127.0.0.1:{srv.server_address[1]}/"
AXE = axe_js()
if not AXE:
    print("FAIL axe-core not available (pip install axe-playwright-python)"); sys.exit(1)
NAMES = list(build_public.PAGES)
UA = {"win": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36",
      "mac": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/17 Safari/605.1.15",
      "linux": "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120 Safari/537.36",
      "ipad": "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Version/17 Mobile/15E148 Safari/604.1"}
requests, errors = [], []
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("PW_CHROME") or None)
        ctx = b.new_context(viewport={"width": 1280, "height": 800}, user_agent=UA["linux"], reduced_motion="reduce")
        pg = ctx.new_page()
        pg.on("request", lambda r: requests.append(r.url))
        pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.on("console", lambda m: errors.append(m.text) if m.type in ("error", "warning") else None)

        def pages_open():
            for n in NAMES:
                pg.goto(f"{BASE}{n}/"); pg.wait_for_load_state("networkidle")
                assert pg.title() == build_public.PAGES[n][1], n
                assert "mass spectrometry" in pg.title().lower() or "Mass spectrometry" in pg.title(), n
                assert pg.get_attribute("link[rel=canonical]", "href") == f"{build_public.SITE}{n}/", n
                assert pg.locator("h1").count() == 1 and pg.locator("nav[aria-label=Main] a[aria-current=page]").count() == 1, n
            assert not [u for u in requests if not u.startswith(BASE)], [u for u in requests if not u.startswith(BASE)]
            assert not errors, errors[:3]
        step("each page opens, has its title, one h1, one current nav link, no outside request, no script error", pages_open)

        def no_sideways():
            bad = []
            for w, h in ((360, 780), (390, 844), (820, 1180), (1180, 820), (1280, 720), (1440, 900)):
                pg.set_viewport_size({"width": w, "height": h})
                for n in NAMES:
                    pg.goto(f"{BASE}{n}/")
                    if not pg.evaluate("document.documentElement.scrollWidth <= innerWidth"): bad.append((w, n))
            assert not bad, bad
        step("no sideways scroll from 360 to 1440 px, tablet in both orientations", no_sideways)

        def printed():
            # printed pages from a dark system: light colours, nothing cut at the right edge, no heading alone at the foot of a page
            q = b.new_page(viewport={"width": 718, "height": 1000}, color_scheme="dark"); bad = []
            for url in NAMES:
                q.emulate_media(media="screen", color_scheme="dark"); q.goto(f"{BASE}{url}/"); q.emulate_media(media="print", color_scheme="dark")
                r = q.evaluate("""() => { const s = e => getComputedStyle(e), lum = c => { const m = c.match(/[\\d.]+/g).map(Number); return m[3] === 0 ? 255 : (m[0] + m[1] + m[2]) / 3; }, seen = [...document.querySelectorAll('main, main *')].filter(e => e.offsetWidth && !e.closest('.sr'));
                  return { dark: seen.filter(e => lum(s(e).backgroundColor) < 90 && !e.closest('.button,.you')).length, cut: seen.filter(e => e.getBoundingClientRect().right > innerWidth + 1 || (e.scrollWidth > e.clientWidth + 1 && s(e).overflowX !== 'visible')).length,
                    alone: [...document.querySelectorAll('main h2')].filter(h => s(h).breakAfter !== 'avoid').length }; }""")
                if any(r.values()): bad.append((url, r))
            q.close(); assert not bad, (len(bad), bad[:3])
        step("printed pages are light, whole and with no heading left alone", printed)

        def touch_and_keys():
            pg.set_viewport_size({"width": 1280, "height": 800}); pg.goto(f"{BASE}download/")
            small = pg.evaluate("[...document.querySelectorAll('.top a, .button')].filter(a => a.getBoundingClientRect().height < 43.5).map(a => a.textContent)")
            assert not small, small
            pg.keyboard.press("Tab"); assert pg.evaluate("document.activeElement.className") == "skip"
            for _ in range(7): pg.keyboard.press("Tab")
            assert pg.evaluate("document.activeElement.tagName") == "A"
            assert pg.evaluate("getComputedStyle(document.activeElement).outlineStyle") != "none", "visible focus"
        step("nav and buttons are 44 px tall, Tab reaches them with a visible focus", touch_and_keys)

        def os_cards():
            for os_name, ident in (("win", "dl-win"), ("mac", "dl-mac"), ("linux", "dl-linux")):
                c = b.new_context(viewport={"width": 1280, "height": 800}, user_agent=UA[os_name]); q = c.new_page()
                q.goto(f"{BASE}download/")
                assert q.evaluate("document.documentElement.dataset.os") == os_name, os_name
                assert q.evaluate(f"document.getElementById('{ident}').getBoundingClientRect().left") < 200, os_name   # the first card of the row
                assert q.is_visible(f"#{ident} .you") and q.is_visible("[data-os-line]"), os_name
                c.close()
            c = b.new_context(viewport={"width": 820, "height": 1180}, user_agent=UA["ipad"], has_touch=True); q = c.new_page()
            q.goto(f"{BASE}download/")
            assert q.evaluate("document.documentElement.dataset.os") == "browser"
            assert "There is no app" in q.inner_text("[data-os-line]")
            assert not q.locator(".you:visible").count(); c.close()
        step("the download card of the visitor's system is first and marked; a tablet is sent to the browser", os_cards)

        def without_script():
            c = b.new_context(viewport={"width": 1280, "height": 800}, java_script_enabled=False); q = c.new_page()
            q.goto(f"{BASE}download/")
            assert all(q.is_visible(f"#{i}") for i in ("dl-win", "dl-mac", "dl-linux")) and q.is_hidden("[data-os-line]")
            c.close()
        step("with no script every system card is shown and nothing says «your system»", without_script)

        def axe_clean():
            ax = b.new_context(viewport={"width": 1400, "height": 900}, bypass_csp=True, user_agent=UA["win"]).new_page()   # only axe's own injection needs the CSP out of the way
            for n in NAMES:
                for scheme in ("light", "dark"):
                    ax.emulate_media(color_scheme=scheme)
                    ax.goto(f"{BASE}{n}/"); ax.add_script_tag(path=AXE)
                    v = ax.evaluate("""() => axe.run(document, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})
                        .then(r => r.violations.map(v => [v.id, v.impact, v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')]))""")
                    assert not v, (n, scheme, v)
        step("axe (WCAG 2.2 AA): the three pages, light and dark", axe_clean)
        b.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
finally:
    srv.shutdown()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
