"""No flash of the wrong theme: while the stylesheets and scripts of a page are still being fetched (delayed on purpose) the first frames already have the
background of the theme (system dark / saved dark / saved light), in the app."""
# covers: tools/tema_testa.py
import sys, os, re; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import lib
real_wait = lib._real_wft      # the patched wait_for_timeout asks the page, which is held on purpose here
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
DARK, LIGHT_APP = (0x14, 0x17, 0x1b), (0xf2, 0xf5, 0xf9)
def near(a, b): return all(abs(x - y) <= 3 for x, y in zip(a, b))
def early_pixel(b, url, scheme, pref):
    """Opens url with its stylesheets and external scripts held back and returns the computed background of <html> read before any of them ran
    (headless Chromium paints no frame while they are pending, so the computed style is what the first frame will use)."""
    ctx = b.new_context(color_scheme=scheme, viewport={"width": 800, "height": 600}, reduced_motion="reduce")
    if pref: ctx.add_init_script("try{localStorage.setItem('mzlab.prefs',JSON.stringify({theme:'%s'}))}catch(e){}" % pref)
    pg = ctx.new_page(); held = []; free = []
    def hold(route):
        route.continue_() if free else held.append(route)
    for pat in ("**/*.css", "**/static/i18n.js", "**/static/telefono.js"): pg.route(pat, hold)
    pg.goto(url, wait_until="commit"); real_wait(pg, 300)
    assert held, "nothing was held back"
    c = pg.evaluate("getComputedStyle(document.documentElement).backgroundColor")
    px = tuple(int(x) for x in re.findall(r"\d+", c)[:3])
    free.append(1)
    for h in held: h.continue_()
    real_wait(pg, 300); ctx.close(); return px
r = Run(port=8970, wd="/tmp/wd_tl")
try:
    with sync_playwright() as p:
        r.page(p); b = r.b; root = f"http://127.0.0.1:{r.port}/"
        cases = [("app", root, LIGHT_APP)]
        for nm, url, light in cases:
            step(nm + ": system dark, no saved choice -> light at the first frame (light is the default)", lambda url=url, light=light: (lambda px: (_ for _ in ()).throw(AssertionError(px)) if not near(px, light) else None)(early_pixel(b, url, "dark", None)))
            step(nm + ": saved auto over a dark system -> dark", lambda url=url: (lambda px: (_ for _ in ()).throw(AssertionError(px)) if not near(px, DARK) else None)(early_pixel(b, url, "dark", "auto")))
            step(nm + ": saved dark over a light system -> dark", lambda url=url: (lambda px: (_ for _ in ()).throw(AssertionError(px)) if not near(px, DARK) else None)(early_pixel(b, url, "light", "dark")))
            step(nm + ": saved light over a dark system -> light", lambda url=url, light=light: (lambda px: (_ for _ in ()).throw(AssertionError(px)) if not near(px, light) else None)(early_pixel(b, url, "dark", "light")))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
