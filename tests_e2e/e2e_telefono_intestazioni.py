"""Panel headers in the forced portrait workspace (390 and 360 px, touch): every header control, the maximise and close buttons included, stays inside its card.
The 44 px touch floor made the spectrum header wider than the card, so the close button was cut off and could not be tapped.
Run from the repo root: python3 tests_e2e/e2e_telefono_intestazioni.py"""
# covers: mzlab/web/app.css, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
SKIP = "try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');sessionStorage.setItem('mzlab.coiReload','1');}catch(_){}"
# [panel, control, right edge, card right edge] for each visible header control that sticks out of its card
OUT = """() => [...document.querySelectorAll('.pnl')].flatMap(p => { const R = p.getBoundingClientRect().right;
  return [...p.querySelectorAll('.hd button, .hd select, .hd input')].filter(e => e.getClientRects().length && !e.closest('.hmore,[hidden]'))
    .map(e => [p.className.slice(0, 20), e.className.toString().slice(0, 16) || e.tagName, Math.round(e.getBoundingClientRect().right), Math.round(R)]).filter(x => x[2] > x[3] + 1); })"""
r = Run(port=8941, wd="/tmp/wd_tel_hd")
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch()
        for w, h in ((390, 844), (360, 740)):
            c = r.b.new_context(viewport={"width": w, "height": h}, has_touch=True, is_mobile=True, user_agent=IPHONE); c.add_init_script(SKIP)
            pg = c.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
            pg.goto(f"http://127.0.0.1:{r.port}/?telefono=0")
            wait_for_js(pg, "typeof E !== 'undefined' && !document.documentElement.classList.contains('phone')"); ready(pg)
            with pg.expect_file_chooser() as fc: pg.evaluate("document.getElementById('pick').click()")
            fc.value.set_files([str(EX / "FullScan-0min.mzML")])
            wait_for_js(pg, "E.files.filter(f => !f.gone).length >= 1", 120000)
            if pg.locator("#opbtn").is_visible(): pg.tap("#opbtn")
            wait_for_js(pg, "E.panels.some(q => q.type === 'spec')", 60000); ready(pg)
            def inside(pg=pg):
                frames(pg, 12)
                bad = pg.evaluate(OUT); assert not bad, bad
                assert pg.evaluate("document.documentElement.scrollWidth") <= pg.viewport_size["width"]
                pg.tap(".pnl.spec .hd .x"); wait_for_js(pg, "!E.panels.some(q => q.type === 'spec')")      # the close button of the spectrum can be tapped
            step(f"{w} px: the header controls of the chromatogram and spectrum cards stay inside the card, the spectrum closes with a tap", inside)
            c.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
