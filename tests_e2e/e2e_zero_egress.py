"""Zero egress: with the AI assistant off, loading the MRM example files, opening them and moving between the tabs sends no
request to any origin other than the page itself (no CDN, font, analytics or error-report Worker). SECURITY.md promises
it; a new script that called out would fail here."""
# covers: mzlab/web/index.html, .github/SECURITY.md
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from urllib.parse import urlsplit
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
urls = []
r = Run(port=8957, wd="/tmp/wd_zero_egress")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.context.on("request", lambda q: urls.append(q.url))       # the context also sees the requests of workers and frames
        pg.reload(); pg.wait_for_selector("#sb-panel-file #demo")
        def assistant_off():
            on = pg.evaluate("Object.keys(localStorage).filter(k => /llm|assist/i.test(k) && /^(1|true|on)$/i.test(localStorage.getItem(k)))")
            assert not on, f"the assistant is on before the test: {on}"
        step("the assistant is off by default", assistant_off)
        def examples():
            if not pg.is_visible("#demochoice"): pg.click("#demobtn")
            pg.click("#demochoice [data-demo=mrm]")
            pg.wait_for_function("document.querySelectorAll('#flist [data-k=time]').length===9", timeout=60000)
            pg.click("text=Load data"); ready(pg)
        step("the MRM example files load and open", examples)
        def tabs():
            for t in pg.locator("[role=tab]").all()[:6]:
                if t.is_visible(): t.click(); frames(pg, 3)
            pg.wait_for_load_state("networkidle")
        step("every visible tab opens", tabs)
        def same_origin():
            mine = f"127.0.0.1:{r.port}"
            out = sorted({u for u in urls if urlsplit(u).scheme in ("http", "https", "ws", "wss") and urlsplit(u).netloc != mine})
            assert len(urls) > 20, f"too few requests seen ({len(urls)}): the listener missed the page"
            assert not out, f"{len(out)} request(s) to another origin: {out[:5]}"
        step("no request leaves the page's own origin", same_origin)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
