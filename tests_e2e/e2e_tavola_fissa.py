"""Periodic table: hovering any of the 118 elements never moves or resizes the grid, the info box or the text beside it
(constant size of the detail area). Light layout at narrow and wide widths."""
# covers: mzlab/web/tavola-periodica.js, mzlab/web/tables.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
# boxes of the info area, the grid, the gap text and the first/last cell, rounded to 0.1 px
BOXES = """()=>{const q=s=>{const e=document.querySelector('#refbody '+s);if(!e)return null;const r=e.getBoundingClientRect();return [r.x,r.y,r.width,r.height].map(v=>Math.round(v*10)/10)};
 return {pt:q('.pt'),info:q('.pt-info'),gap:q('.pt-gap'),first:q('.pt-c'),last:q('.pt-c:last-of-type'),body:q(''),inner:document.querySelector('#refbody .pt-info').clientWidth}}"""
r = Run(port=8981, wd="/tmp/wd_tavola_fissa")
try:
    with sync_playwright() as p:
        pg = r.page(p); ready(pg)
        def keyboard():
            pg.click("#np-pt")
            pg.click("#refbody .pt-c[data-s=Cl]")
            pg.hover("#refbody .pt-c[data-s=H]")
            pg.keyboard.press("Tab")
            assert pg.locator("#pt-info:focus").count() == 1
            pg.keyboard.press("Shift+Tab")
            assert pg.locator("#refbody .pt-c.pin[data-s=Cl]:focus").count() == 1
            pg.keyboard.press("Enter")
            assert pg.locator("#refbody .pt-c.pin").count() == 0
            pg.keyboard.press("ArrowRight")
            assert pg.locator("#refbody .pt-c[data-s=Ar]:focus").count() == 1
            assert pg.locator('#refbody .pt-c[tabindex="0"]').count() == 1
            pg.keyboard.press("Escape")
            pg.wait_for_selector("#np-pt:focus")
        step("Tab returns to the clicked element even after hovering another tile", keyboard)
        def run(w, h):
            pg.set_viewport_size({"width": w, "height": h})
            pg.evaluate(f"document.querySelector('#refdlg') && document.querySelector('#refdlg').close()")
            pg.evaluate("document.querySelector('#np-pt').click()"); wait_for_js(pg, "document.querySelectorAll('#refbody .pt-c').length >= 118")
            syms = pg.evaluate("[...document.querySelectorAll('#refbody .pt-c')].map(c=>c.dataset.s)")
            assert len(syms) >= 118, len(syms)
            # classic (non-overlay) scrollbars would narrow the box for elements with long isotope lists; headless overlay bars cannot show it, so pin the cause
            assert 'stable' in pg.evaluate("getComputedStyle(document.querySelector('#refbody .pt-info')).scrollbarGutter")
            base = pg.evaluate(BOXES); bad = []
            for s in syms:
                pg.locator(f'#refbody .pt-c[data-s="{s}"]').hover(); b = pg.evaluate(BOXES)
                if b != base: bad.append((s, {k: (base[k], b[k]) for k in b if b[k] != base[k]}))
            assert not bad, (w, bad[:3], len(bad))
        for w, h in ((700, 800), (1024, 768), (1440, 900)):
            step(f"{w}px: 118 elements keep the layout", lambda w=w, h=h: run(w, h))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
