"""Follow menu of a linked spectrum: each chromatogram entry has a second line with the file and trace that panel shows (TIC, XIC m/z), cut with an
ellipsis (whole text in the tooltip), no overflow at 1280 and 820 px, keyboard reachable. MZLAB_SHOTS=<dir> writes screenshots (device scale factor 2)."""
# covers: mzlab/web/panel-reveal.js, mzlab/web/app-panels.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import ds
import numpy as np
D = HERE / "shots" / "link_menu_what_tmp"; D.mkdir(parents=True, exist_ok=True)
for t in (0, 60): ds.full_scan(D / f"B_FullMass-t{t}.mzML", t, np.random.default_rng(2026 + t))
SHOTS = os.environ.get("MZLAB_SHOTS")
step = steps = Steps()
r = Run(port=8897, wd="/tmp/wd97")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(D / "B_FullMass-t0.mzML"), str(D / "B_FullMass-t60.mzML")])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); ready(pg)
        pg.evaluate("(()=>{const c=E.panels.find(p=>p.type==='chrom');newSpec(c,5,5.2,E.cur)})()"); ready(pg); pg.wait_for_selector(".pnl.spec .ppair.fol:has(svg.plk)")
        def menu():
            fol = pg.locator(".pnl.spec .ppair.fol").first; fol.focus(); pg.keyboard.press("Enter"); wait_for_js(pg, "!document.getElementById('ctx').hidden")
            notes = pg.locator("#ctx .ctx-note"); assert notes.count() == 2, notes.count()
            t = [notes.nth(i).inner_text() for i in range(2)]
            assert "TIC" in t[0] and "B_FullMass" in t[0], t
            assert "XIC" in t[1] and "m/z 364" in t[1], t
            e0 = pg.locator("#ctx .ctx-two").first; assert "B_FullMass" in e0.get_attribute("title") and "Panel" in e0.get_attribute("title")
            assert "None (fixed spectrum)" in pg.inner_text("#ctx") and pg.locator("#ctx .ctx-note").count() == 2
            b = pg.evaluate("(()=>{const m=document.getElementById('ctx').getBoundingClientRect();return [m.right<=innerWidth,m.left>=0,document.documentElement.scrollWidth<=innerWidth,[...document.querySelectorAll('#ctx .ctx-two')].every(e=>e.scrollWidth<=e.clientWidth+1)]})()")
            assert all(b), b
            if SHOTS: pg.screenshot(path=os.path.join(SHOTS, "link-menu-after.png"), clip=pg.evaluate("(()=>{const m=document.getElementById('ctx').getBoundingClientRect();return {x:Math.max(0,m.x-40),y:Math.max(0,m.y-60),width:m.width+80,height:m.height+80}})()"))
            pg.keyboard.press("Escape")
        step("menu entries carry file and trace", menu)
        def pick():
            pg.locator(".pnl.spec .ppair.fol").first.click(); pg.locator("#ctx .ctx-two").nth(1).click()
            wait_for_js(pg, "E.panels.some(p=>p.type==='spec'&&p.link&&E.panels.find(q=>q.id===p.link).type==='xic')")
        step("a click on the two-line entry still picks the chromatogram", pick)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
