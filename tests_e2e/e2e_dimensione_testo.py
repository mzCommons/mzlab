"""Text size in Settings: four sizes, kept between visits, applied to the whole interface and to the chart labels, the pointer still lands
on the right sample at the largest size, no horizontal overflow, saved figures keep their size. Synthetic data."""
# covers: mzlab/web/settings.js
import sys, os, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import synth
TZ = 1.12; NORMAL = 13 * TZ      # the site factor of «Normal» (settings.js a11yApply)
step = steps = Steps()
r = Run(port=8885, wd="/tmp/wd_dim_testo")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 900})
        shutil.rmtree("/tmp/s_dim_testo", ignore_errors=True)
        stage(pg, synth.make_series("/tmp/s_dim_testo", [0, 15, 60])); pg.click("text=Load data"); ready(pg)
        fs = "getComputedStyle(document.body).fontSize"
        def choose(v):
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            pg.locator(f'#uipset input[name="uip-size"][value="{v}"]').check(force=True)
            pg.click("#uip-x")
            wait_for_js(pg, f"(document.documentElement.dataset.a11ySize || '') === '{v}'"); frames(pg, 3)      # the choice applied and the charts redrawn
        def four():
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            assert pg.locator('#uipset input[name="uip-size"]').count() == 4 and pg.locator('#uipset input[name="uip-size"]:checked').get_attribute("value") == "", "four sizes, Normal by default"
            pg.click("#uip-x")
            assert abs(float(pg.evaluate(fs)[:-2]) - NORMAL) < .01      # «Normal» is 13 px times the site factor
        step("four sizes in Settings, Normal by default", four)
        def sizes():
            got = {}
            for v in ("sm", "lg", "xl", ""):
                choose(v); got[v] = float(pg.evaluate(fs)[:-2])
            assert got["sm"] < got[""] < got["lg"] < got["xl"] and abs(got[""] - NORMAL) < .01, got
        step("body text follows the choice", sizes)
        def labels():
            def lab():       # tick-label font of the first chromatogram, as the canvas gets it
                return pg.evaluate("fpx(12)")
            choose(""); a = lab(); choose("xl"); b = lab()
            assert abs(float(a.split("px")[0]) - 12 * TZ) < .06 and abs(float(b.split("px")[0]) - 12 * 1.3 * TZ) < .06 and a.endswith("px system-ui"), (a, b)
            pg.evaluate("EXPORTING = true"); c = pg.evaluate("fpx(12)"); pg.evaluate("EXPORTING = false")
            assert c == "12px system-ui", "saved figures keep their size"
        step("chart labels follow it, saved figures do not", labels)
        def kept():
            choose("lg"); pg.reload(); ready(pg)
            assert pg.evaluate("document.documentElement.dataset.a11ySize") == "lg" and float(pg.evaluate(fs)[:-2]) > 14.5
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            assert pg.locator('#uipset input[name="uip-size"]:checked').get_attribute("value") == "lg"
            pg.click("#uipset #uip-reset"); pg.wait_for_selector("#uipset")
            assert pg.evaluate("document.documentElement.dataset.a11ySize") is None, "Reset to defaults brings Normal back"
            pg.click("#uip-x")
        step("kept between visits; Reset to defaults", kept)
        def layout():
            choose("xl")
            for w in (1400, 1000, 700):
                pg.set_viewport_size({"width": w, "height": 900}); wait_for_js(pg, f"innerWidth === {w}"); frames(pg, 3)
                m = pg.evaluate("document.documentElement.scrollWidth - innerWidth"); assert m <= 0, ("page overflows", w, m)
            pg.set_viewport_size({"width": 1400, "height": 900}); wait_for_js(pg, "innerWidth === 1400"); frames(pg, 3)
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            assert pg.evaluate("(() => { const d = document.querySelector('#uipset'); return d.scrollWidth - d.clientWidth; })()") <= 0, "settings panel overflows"
            bad = pg.evaluate("""() => [...document.querySelectorAll('header button, #tools button, #dfiles button')].filter(b => b.offsetParent && b.scrollWidth > b.clientWidth + 2 && getComputedStyle(b).overflow !== 'visible').map(b => b.id || b.textContent.trim().slice(0, 20))""")
            assert not bad, ("clipped buttons", bad)
            pg.click("#uip-x")
        step("largest size: no overflow, panel and bars intact", layout)
        def pointer():
            res = []
            for v in ("", "xl"):
                choose(v)
                c = pg.evaluate("(() => { const c = [...document.querySelectorAll('canvas')].filter(c => c.offsetWidth > 50)[0]; const b = c.getBoundingClientRect(); return [b.left + b.width * .5, b.top + b.height * .5]; })()")
                pg.mouse.move(c[0] - 30, c[1]); pg.mouse.move(c[0], c[1]); wait_for_js(pg, "/\\d+\\.\\d+ min · /.test(document.body.innerText)"); frames(pg, 3)
                res.append(pg.evaluate("document.body.innerText.match(/(\\d+\\.\\d+) min · /)?.[1]"))
            assert res[0] and res[1] and abs(float(res[0]) - float(res[1])) < 0.25, ("the pointer reads another time at the largest size", res)      # the plot area differs a little (wider margins), not by a zoom factor (the CSS zoom shifted it by 0.7 min or more)
        step("pointer on a chart reads the same time at every size", pointer)
        def desktop():
            pg.evaluate("window.MZLAB_DESKTOP = true; QA11Y.apply({})"); n = float(pg.evaluate(fs)[:-2]); pg.evaluate("QA11Y.apply({ size: 'xl' })"); x = float(pg.evaluate(fs)[:-2])
            pg.evaluate("window.MZLAB_DESKTOP = false; QA11Y.apply({})")
            assert abs(n - 13 * 1.15) < .05 and x > n, ("the desktop app starts 15% larger", n, x)
        step("desktop app: Normal starts 15% larger", desktop)
        try: pg.evaluate("document.querySelector('#uipset')?.remove()")
        except Exception: pass
finally:
    r.close(); r.report()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n, "" if s == "ok" else s)
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
