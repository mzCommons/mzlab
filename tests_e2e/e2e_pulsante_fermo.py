# e2e_pulsante_fermo: the side-panel toggle (#sb-toggle) and the tabs after it stay where they are when the view goes from Data to Drawing and back
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
BOX = "() => ['#sb-toggle', '#nav button[data-v=data]', '#nav button[data-v=draw]'].map(s => { const r = document.querySelector(s).getBoundingClientRect(); return [r.x, r.y, r.width].map(v => Math.round(v * 2) / 2); })"
r = Run(port=8885, wd="/tmp/wd_pulsante_fermo")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def go(v):
            pg.click(f"#nav button[data-v={v}]"); wait_for_js(pg, f"S.view === '{v}'"); frames(pg, 3)
        def same(w, h):
            def f():
                pg.set_viewport_size({"width": w, "height": h}); pg.reload(); wait_for_js(pg, "document.getElementById('sb-toggle') && document.getElementById('sb-toggle').dataset.lbl === '1'"); frames(pg, 3)      # a reload: the label of a narrow window is written at the start
                go("data"); a = pg.evaluate(BOX)
                go("draw"); b = pg.evaluate(BOX)
                go("data"); c = pg.evaluate(BOX)
                assert a == b, f"Data {a} -> Drawing {b}"
                assert a == c, f"Data {a} -> Drawing -> Data {c}"
            return f
        for w, h in ((1280, 800), (1440, 900), (1180, 820), (1024, 768), (899, 1000), (820, 1180), (768, 1024)):
            step(f"{w} px: toggle and tabs do not move between Data and Drawing", same(w, h))
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
