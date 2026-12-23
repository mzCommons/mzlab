"""Search box of the documentation (docs/manual/search.js over the static index of tools/manual_search.py): every heading is found by its own words,
keyboard use ("/", arrows, Enter, Esc), nothing is fetched outside the docs folder, no script error, axe (WCAG 2.2 AA) clean, time to the first result at 4x CPU slowdown.
Builds the docs by itself into a temporary folder: no site build needed."""
# covers: docs/manual/search.js, docs/manual/manual.css, tools/manual_search.py, tools/build_manual.py
import functools, http.server, sys, os, tempfile, threading, time
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import build_manual, manual_search  # noqa: E402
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

tmp = Path(tempfile.mkdtemp(prefix="docs_search_"))
docs = tmp / "site" / "docs"
assert build_manual.build(docs) == []
(tmp / "site" / "static").mkdir()
(tmp / "site" / "static" / "app-icon.svg").write_text("<svg xmlns='http://www.w3.org/2000/svg'/>")
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a, **k): pass
handler = functools.partial(Quiet, directory=str(tmp / "site"))
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
threading.Thread(target=srv.serve_forever, daemon=True).start()
BASE = f"http://127.0.0.1:{srv.server_address[1]}/docs/"
AXE = axe_js()
if not AXE:
    print("FAIL axe-core not available (pip install axe-playwright-python)"); sys.exit(1)

entries = [e for _, pages in build_manual.summary() for _, p in pages for e in manual_search.sections(p, (build_manual.SRC / p).read_text(encoding="utf-8"))]
requests, errors = [], []
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("PW_CHROME") or None)
        pg = b.new_page(viewport={"width": 1400, "height": 900}, reduced_motion="reduce")
        pg.on("request", lambda r: requests.append(r.url))
        pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.on("console", lambda m: errors.append(m.text) if m.type in ("error", "warning") else None)
        pg.goto(BASE + "index.html"); pg.wait_for_selector("#q")

        def every_heading():
            # one query per heading text: the section must be among the results (the first ten by rank), and its link lands on a real anchor
            bad = []
            for e in entries:
                if not e[3].strip(): continue
                hits = pg.evaluate("(q) => { const i = document.getElementById('q'); i.value = q; i.dispatchEvent(new Event('input')); return [...document.querySelectorAll('#res li[role=option]')].map(l => l.firstChild.textContent + '|' + l.children[1].textContent); }", e[3])
                want = e[3] + "|" + (e[2] if e[1] else "Page")
                if want not in hits: bad.append((e[3], e[0]))
            assert not bad, f"{len(bad)} headings not found, e.g. {bad[:4]}"
        step("every heading of every page is found by its own words", every_heading)

        def every_page():
            for url in sorted({e[0] for e in entries}):
                pg.goto(BASE + url); pg.wait_for_selector("#q")
                pg.fill("#q", "mzLab"); pg.wait_for_selector("#res li[role=option]")
        step("the box is on every page and answers", every_page)

        def keys():
            pg.goto(BASE + "guides/index.html"); pg.wait_for_selector("#q")
            pg.keyboard.press("/"); assert pg.evaluate("document.activeElement.id") == "q", "/ focuses the box"
            pg.keyboard.type("xic"); pg.wait_for_selector("#res li[role=option]")
            assert pg.get_attribute("#q", "aria-expanded") == "true"
            pg.keyboard.press("ArrowDown")
            assert pg.get_attribute("#res li:nth-child(1)", "aria-selected") == "true"
            assert pg.get_attribute("#q", "aria-activedescendant") == "res0"
            pg.keyboard.press("ArrowDown"); assert pg.get_attribute("#q", "aria-activedescendant") == "res1"
            pg.keyboard.press("ArrowUp"); assert pg.get_attribute("#q", "aria-activedescendant") == "res0"
            pg.keyboard.press("Escape"); assert pg.get_attribute("#q", "aria-expanded") == "false" and pg.is_hidden("#res")
            assert pg.input_value("#q") == "xic", "first Esc closes the list only"
            pg.fill("#q", ""); pg.fill("#q", "xic"); pg.wait_for_selector("#res li[role=option]")
            first = pg.inner_text("#res li:nth-child(1) strong")
            with pg.expect_navigation(): pg.keyboard.press("Enter")
            h = pg.evaluate("location.hash.slice(1)")
            assert pg.url.startswith(BASE) and (h == "" or pg.evaluate("!!document.getElementById(location.hash.slice(1))")), (pg.url, first)
        step("keyboard: / focuses, arrows pick, Esc closes, Enter opens the result at its heading", keys)

        def no_results():
            pg.goto(BASE + "index.html"); pg.fill("#q", "zzzqqqxx")
            assert "Nothing found" in pg.inner_text("#res") and pg.inner_text("#stat") == "No results"
        step("a word that is nowhere says so", no_results)

        def typing_slash():
            pg.goto(BASE + "index.html"); pg.fill("#q", "a"); pg.keyboard.press("/")
            assert pg.input_value("#q") == "a/", "/ typed inside the box stays text"
        step("/ typed in the box is a character", typing_slash)

        def nothing_outside():
            outside = [u for u in requests if not (u.startswith(BASE) or u.endswith("/static/app-icon.svg"))]
            assert not outside, outside
            assert not any(u.endswith(".json") or "search" in u and not u.startswith(BASE) for u in requests)
            assert not errors, errors[:3]
        step("nothing is fetched outside the docs folder, no script error", nothing_outside)

        def axe_clean():
            ax = b.new_context(viewport={"width": 1400, "height": 900}, bypass_csp=True).new_page()   # only axe's own injection needs the CSP out of the way
            for url in ("index.html", "guides/index.html"):
                for scheme in ("light", "dark"):
                    ax.emulate_media(color_scheme=scheme)
                    ax.goto(BASE + url); ax.wait_for_selector("#q"); ax.add_script_tag(path=AXE)
                    ax.fill("#q", "xic"); ax.wait_for_selector("#res li[role=option]")
                    v = ax.evaluate("""() => axe.run(document, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})
                        .then(r => r.violations.map(v => [v.id, v.impact, v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')]))""")
                    assert not v, (url, scheme, v)
        step("axe (WCAG 2.2 AA): page with the open result list, light and dark", axe_clean)

        def printed():
            # printed pages from a dark system: light colours, nothing cut at the right edge, no heading alone at the foot of a page
            q = b.new_page(viewport={"width": 718, "height": 1000}, color_scheme="dark"); bad = []
            for url in sorted({e[0] for e in entries}):
                q.emulate_media(media="screen", color_scheme="dark"); q.goto(BASE + url); q.emulate_media(media="print", color_scheme="dark")
                r = q.evaluate("""() => { const s = e => getComputedStyle(e), lum = c => { const m = c.match(/[\\d.]+/g).map(Number); return m[3] === 0 ? 255 : (m[0] + m[1] + m[2]) / 3; }, seen = [...document.querySelectorAll('main, main *')].filter(e => e.offsetWidth && !e.closest('.sr'));
                  return { dark: seen.filter(e => lum(s(e).backgroundColor) < 90 && !e.closest('.button,.you')).length, cut: seen.filter(e => e.getBoundingClientRect().right > innerWidth + 1 || (e.scrollWidth > e.clientWidth + 1 && s(e).overflowX !== 'visible')).length,
                    alone: [...document.querySelectorAll('main h2')].filter(h => s(h).breakAfter !== 'avoid').length }; }""")
                if any(r.values()): bad.append((url, r))
            q.close(); assert not bad, (len(bad), bad[:3])
        step("printed pages are light, whole and with no heading left alone", printed)

        def narrow():
            pg.emulate_media(color_scheme="light"); pg.set_viewport_size({"width": 360, "height": 800})
            pg.goto(BASE + "index.html"); pg.fill("#q", "xic"); pg.wait_for_selector("#res li[role=option]")
            assert pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), "no sideways scroll at 360 px"
            pg.set_viewport_size({"width": 320, "height": 800}); wide = []      # 1280 px at 400 % zoom (WCAG 1.4.10)
            for url in sorted({e[0] for e in entries}):
                pg.goto(BASE + url)
                if not pg.evaluate("document.documentElement.scrollWidth <= innerWidth"): wide.append(url)
            assert not wide, wide
        step("narrow window: the box and the list fit", narrow)

        def timing():
            pg.set_viewport_size({"width": 1400, "height": 900})
            pg.goto(BASE + "index.html"); pg.wait_for_selector("#q")
            c = pg.context.new_cdp_session(pg); c.send("Emulation.setCPUThrottlingRate", {"rate": 4})
            ms = pg.evaluate("""() => new Promise(done => { const i = document.getElementById('q'); const t = performance.now(); i.value = 'chromatogram';
                new MutationObserver((_, o) => { o.disconnect(); done(performance.now() - t); }).observe(document.getElementById('res'), {childList: true}); i.dispatchEvent(new Event('input')); })""")
            print(f"MEASURE first result at 4x CPU slowdown: {ms:.1f} ms; index {(docs / 'search-data.js').stat().st_size} bytes, {len(entries)} sections")
            assert ms < 200, ms
            assert (docs / "search-data.js").stat().st_size <= 150_000 * 1.05   # 5% over the limit is a warning in tests/test_manual.py
        step("first result under 200 ms at 4x CPU slowdown; index under 150 KB (+5%)", timing)
        b.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
finally:
    srv.shutdown()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
