"""The tools row (#tools) and the panel bar (#pbar) of Data never scroll on their own: with the wheel over a bar the page scrolls, the bar keeps its place and is not cut."""
# covers: mzlab/web/app-pbar.css, mzlab/web/app-data-toolbar.css
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
D = synth("barrefisse")
r = Run(port=8898, wd="/tmp/wd_barre_ferme")
GEOM = "s => { const e = document.querySelector(s), b = e.getBoundingClientRect(); return {top: Math.round(b.top), h: Math.round(b.height), st: e.scrollTop} }"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1440, "height": 700})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        for mz in (412.1364, 305.0702, 412.1364): pg.evaluate("m=>xicDirect(m)", mz); ready(pg)
        def no_vertical_scroll():
            for s in ("#tools", "#pbar"):
                oy = pg.evaluate("s => getComputedStyle(document.querySelector(s)).overflowY", s)
                assert oy in ("hidden", "clip"), (s, oy)
        step("the bars are not vertical scroll containers", no_vertical_scroll)
        def wheel_over_bars():
            # content one step taller than the box, as the zoom or a padding can make it: the case that used to scroll the bar
            pg.add_style_tag(content="#tools,#pbar{max-height:34px!important;height:34px!important}#tools>*,#pbar>*{margin-bottom:24px}")
            frames(pg, 3)
            for w, h in ((1440, 700), (1024, 768), (768, 1024)):
                pg.set_viewport_size({"width": w, "height": h}); frames(pg, 3)
                pg.evaluate("scrollTo(0, 200)"); frames(pg, 3)
                for s in ("#tools", "#pbar"):
                    g0 = pg.evaluate(GEOM, s); y0 = pg.evaluate("scrollY")
                    box = pg.evaluate("s => { const b = document.querySelector(s).getBoundingClientRect(); return [b.left + 40, b.top + b.height / 2] }", s)
                    pg.mouse.move(box[0], box[1])
                    for _ in range(3): pg.mouse.wheel(0, 60); frames(pg, 2)
                    frames(pg, 3)
                    g1 = pg.evaluate(GEOM, s)
                    assert g1["st"] == 0, ("bar scrolled inside", s, w, g1)
                    assert g1["top"] == g0["top"] and g1["h"] == g0["h"], ("bar moved or changed height", s, w, g0, g1)
                    assert pg.evaluate("scrollY") > y0, ("page did not scroll", s, w)
        step("wheel over the tools row and the panel bar scrolls the page, not the bar (1440, 1024, 768 px)", wheel_over_bars)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
