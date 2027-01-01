"""Natural phones use the workspace in landscape. Exercise rotation with a real example,
the two overrides, and the lightweight legacy viewer in Chromium touch emulation."""
# covers: mzlab/web/telefono.js, mzlab/web/telefono-scheda.js, mzlab/web/leggera.js, mzlab/web/app-phone.css, mzlab/web/lang/en/phone.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback
        steps.append((name, "FAIL " + str(traceback.extract_tb(e.__traceback__)[-1]) + str(e).split("\n")[0][:200]))
    print(steps[-1])
IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
r = Run(port=8903, wd="/tmp/wdtel")
try:
    with sync_playwright() as p:
        pg = r.page(p)                                       # a computer first: unchanged
        U = f"http://127.0.0.1:{r.port}/"
        def desktop():
            assert not pg.evaluate("document.documentElement.classList.contains('phone')")
            # Flow sits between Data and Drawing; the canvas is inside it.
            assert pg.evaluate("[...document.querySelectorAll('#nav button')].filter(b => b.offsetParent !== null).map(b => b.dataset.v || b.id)") == ["data", "flow", "draw"] and pg.is_hidden("#phone")
        for width in (1280, 1440):
            pg.set_viewport_size({"width": width, "height": 900})
            step(f"computer {width}: three tabs, no phone card", desktop)
        pg.close()
        def rotate(w, h, scheme, upright):
            size = {"width": w, "height": h}
            wide = {"width": h, "height": w}
            ctx = r.b.new_context(viewport=size if upright else wide, has_touch=True, is_mobile=True,
                                  user_agent=IPHONE, color_scheme=scheme, reduced_motion="reduce")
            try:
                q = ctx.new_page()
                q.add_init_script("localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));sessionStorage.setItem('mzlab.coiReload','1')")
                q.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
                q.on("console", lambda m: r.errs.append(("console.error", m.text)) if m.type == "error" else None)
                q.goto(U); wait_for_js(q, "window.qqReady===true", 120000); ready(q)
                q.evaluate("window.samePage = true")
                def portrait():
                    q.set_viewport_size(size)
                    q.wait_for_selector("#rotate-phone[open]")
                    assert q.get_by_role("dialog", name="Rotate your phone to landscape").is_visible()
                    q.keyboard.press("Escape")
                    q.evaluate("document.querySelector('#nav button').focus()")
                    assert q.evaluate("document.activeElement.id === 'rotate-phone' && window.samePage")
                    assert q.is_hidden("#phone") and not q.locator("#rotate-phone :is(button,[role=button]):visible").count()
                    assert q.evaluate("""() => {
                      const d = document.querySelector('#rotate-phone'), box = d.getBoundingClientRect(), text = d.querySelector("div").getBoundingClientRect();
                      const lum = c => {
                        const v = c.match(/[0-9.]+/g).map(Number).map(x => x <= 10 ? x/3294.6 : ((x/255+.055)/1.055)**2.4);
                        return .2126*v[0]+.7152*v[1]+.0722*v[2];
                      };
                      const b = lum(getComputedStyle(d).backgroundColor);
                      return box.width === innerWidth && box.height === innerHeight && !box.x && !box.y &&
                        Math.abs(text.top + text.bottom - innerHeight) < 2 && document.documentElement.scrollWidth <= innerWidth &&
                        [...d.querySelectorAll('h1,p')].every(e => {
                          const c = lum(getComputedStyle(e).color);
                          return (Math.max(c,b)+.05)/(Math.min(c,b)+.05) >= 4.5;
                        });
                    }""")
                    q.screenshot(path=SH + f"rotate_{w}_{scheme}.png")
                if upright: portrait()
                q.set_viewport_size(wide)
                q.wait_for_selector("#rotate-phone", state="hidden"); frames(q, 6)
                assert q.is_hidden("#phone") and q.is_visible("#drop")
                assert q.evaluate("window.samePage && !window.MZLAB_PHONE && window.LEGGERA.on() && document.documentElement.scrollWidth <= innerWidth")
                assert q.locator("#nav [data-v=data]").bounding_box()["height"] >= 44
                with q.expect_file_chooser() as picker: q.tap("#drop")
                picker.value.set_files(str(ROOT / "mzlab/web/esempi/FullScan-0min.mzML"))
                wait_for_js(q, "E.files.some(f => !f.gone)", 120000)
                if q.is_visible("#opbtn"): q.tap("#opbtn")
                wait_for_js(q, "E.panels.some(p => p.type === 'spec' && p._a)", 90000); ready(q)
                assert q.evaluate("""[...document.querySelectorAll('.pnl canvas')].some(el => {
                  const b = el.getBoundingClientRect(); return b.width > 50 && b.height > 20 && b.y < innerHeight && b.bottom > 0;
                })""")
                assert q.evaluate("""() => {
                  const bar = document.querySelector('#pbar'), last = [...bar.querySelectorAll('button')].filter(b => b.offsetWidth).at(-1);
                  bar.scrollLeft = bar.scrollWidth;
                  const edge = last.getBoundingClientRect().right;
                  bar.scrollLeft = 0;
                  return edge <= bar.getBoundingClientRect().right + 1;
                }""")
                q.screenshot(path=SH + f"landscape_{h}_{scheme}.png")
                q.evaluate("""() => { const i = document.createElement('input'); document.body.append(i); i.focus(); }""")
                q.set_viewport_size({"width": h, "height": 180}); frames(q, 3)
                assert q.is_hidden("#rotate-phone")
                portrait()
                q.set_viewport_size(wide); frames(q, 5)
                assert q.is_hidden("#rotate-phone") and q.evaluate("window.samePage && E.files.some(f => !f.gone)")
            finally:
                ctx.close()
        step("390 phone: rotate, load, keyboard resize, return to portrait", lambda: rotate(390, 844, "light", True))
        step("360 phone: direct landscape, load and rotate both ways", lambda: rotate(360, 780, "dark", False))
        for vw, vh, tag in [(390, 844, "portrait"), (844, 390, "landscape")]:
            ctx = r.b.new_context(viewport={"width": vw, "height": vh}, device_scale_factor=2, is_mobile=True, has_touch=True, user_agent=IPHONE)
            q = ctx.new_page(); reqs = []
            q.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
            q.on("console", lambda m: r.errs.append(("console." + m.type, m.text)) if m.type == "error" else None)
            q.on("request", lambda x: reqs.append(x.url))
            def home():
                q.goto(U + "?telefono=1"); q.wait_for_selector("#phone:not([hidden])")
                assert q.evaluate("document.documentElement.classList.contains('phone')")
                vis = q.evaluate("[...document.querySelectorAll('header > *, #nav button')].filter(e=>e.offsetParent!==null).map(e=>e.id||e.dataset.v||e.className)")
                assert vis == ["nav", "phinfo"], vis
                assert q.is_visible("#phone") and q.is_hidden("#loading") and "large screen" in q.inner_text("#phone") and "MB" not in q.inner_text("#phone")
                heavy = [u for u in reqs if any(k in u for k in ("draw.js", "openchemlib", "ketcher", "esempi/", "pyodide", ".wasm", "explore.js", "grafici.js", "hr.js", "banco.js"))]
                assert not heavy, heavy
                assert q.evaluate("document.documentElement.scrollWidth") <= vw
                q.click("#phinfo"); assert q.is_visible("#phmore")
            step(f"{tag}: header with the tabs and info only, nothing heavy downloaded", home)
            q.screenshot(path=SH + f"tel_{tag}_home.png")
            def link():
                assert q.evaluate("document.querySelectorAll('#phone a').length") == 0 and q.is_visible("#phopen")
            step(f"{tag}: the card has the Open anyway button and no link", link)
            ctx.close()

        def reduced_motion():
            ctx = r.b.new_context(viewport={"width": 320, "height": 400}, is_mobile=True,
                                  has_touch=True, user_agent=IPHONE, reduced_motion="reduce")
            try:
                q = ctx.new_page()
                q.goto(U + "?telefono=1")
                q.tap("#phinfo")
                q.evaluate("scrollTo(0, 0)")
                frames(q, 3)
                q.evaluate("scrollTo(0, document.documentElement.scrollHeight)")
                q.wait_for_selector("header.away", state="attached", timeout=5000)
                assert q.locator("header").evaluate("e => getComputedStyle(e).transitionDuration") == "0s"
                q.evaluate("scrollTo(0, 0)")
                q.wait_for_selector("header.away", state="detached", timeout=5000)
                assert q.locator("header").bounding_box()["y"] == 0
            finally:
                ctx.close()
        step("phone: reduced motion hides and restores the header without sliding", reduced_motion)

        def look(scheme):
            ctx = r.b.new_context(viewport={"width": 390, "height": 844}, device_scale_factor=2, is_mobile=True, has_touch=True, user_agent=IPHONE, color_scheme=scheme)
            q = ctx.new_page(); reqs = []; q.on("request", lambda x: reqs.append(x.url))
            q.goto(U + "?telefono=1"); q.wait_for_selector("#phone:not([hidden])", timeout=5000)
            vals = q.evaluate("""() => { const lum = c => { const m = c.match(/[\\d.]+/g).map(Number); const f = v => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4 }; return .2126 * f(m[0]) + .7152 * f(m[1]) + .0722 * f(m[2]) };
                const bgOf = e => { for (; e; e = e.parentElement) { const c = getComputedStyle(e).backgroundColor; if (!/rgba\\(.*, 0\\)|transparent/.test(c)) return c } return "rgb(255,255,255)" };
                const ratio = e => { const a = lum(getComputedStyle(e).color), b = lum(bgOf(e)); return (Math.max(a, b) + .05) / (Math.min(a, b) + .05) };
                return [...document.querySelectorAll("#phone h1, #phone .phw, #phone .pho")].map(e => { const b = e.getBoundingClientRect(); return [e.className || e.tagName, ratio(e), b.height] }) }""")
            for name, ratio, h in vals: assert ratio >= 4.5, (scheme, name, ratio)
            for name, ratio, h in vals[2:]: assert h >= 44, (scheme, name, h)
            assert q.evaluate("document.documentElement.scrollWidth") <= 390
            q.wait_for_timeout(800)
            q.screenshot(path=SH + f"tel_scheda_{scheme}.png")
            heavy = [u for u in reqs if any(k in u for k in ("pyodide", ".wasm", "explore.js", "draw.js", "openchemlib"))]
            assert not heavy, heavy
            ctx.close()
        step("phone: card readable in light theme (contrast >= 4.5, targets >= 44 px), no engine", lambda: look("light"))
        step("phone: card readable in dark theme (contrast >= 4.5, targets >= 44 px), no engine", lambda: look("dark"))
        def open_anyway():
            ctx = r.b.new_context(viewport={"width": 390, "height": 844}, is_mobile=True, has_touch=True, user_agent=IPHONE)
            q = ctx.new_page(); q.goto(U + "?telefono=1"); q.wait_for_selector("#phone:not([hidden])")
            q.click("#phopen"); q.wait_for_function("!document.documentElement.classList.contains('phone')", timeout=15000)
            q.wait_for_function("window.qqReady===true", timeout=60000)
            assert q.is_hidden("#phone") and not q.locator("#rotate-phone").count()
            q.reload(); q.wait_for_function("window.qqReady===true", timeout=60000)      # the choice lasts for the tab
            ctx.close()
        step("phone: Open anyway loads the full program and remembers the choice", open_anyway)
        def ipad():
            ctx = r.b.new_context(viewport={"width": 820, "height": 1180}, is_mobile=True, has_touch=True, device_scale_factor=2,
                                  user_agent="Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15")
            q = ctx.new_page(); q.goto(U); q.wait_for_function("window.qqReady===true", timeout=120000)
            for w, h in ((820, 1180), (1180, 820)):
                q.set_viewport_size({"width": w, "height": h}); frames(q, 3)
                assert not q.evaluate("window.MZLAB_PHONE") and q.is_hidden("#phone") and not q.locator("#rotate-phone").count()
            ctx.close()
        step("iPad in both orientations: full program, no notice", ipad)
finally:
    r.close()
r.report()
assert all(status == "ok" for _, status in steps) and not [e for e in r.errs if e[0] in ("console.error", "pageerror")]
