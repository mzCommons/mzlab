"""Settings gear (text size, theme, chart colours): saved in localStorage, survive a reload, old saved keys (tips, num, tutorial) are ignored.
Palettes and New session: e2e25. Synthetic data, no real lab files."""
# covers: mzlab/web/settings.js
import sys, os, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import synth
step = steps = Steps()
r = Run(port=8822 + 100, wd="/tmp/wd22")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.add_init_script("try{if(!localStorage.getItem('mzlab.prefs'))localStorage.setItem('mzlab.prefs',JSON.stringify({tips:false,num:false,font:90,theme:'auto'}))}catch(e){}")   # a pre-simplification value
        pg.reload(); pg.wait_for_timeout(1500)
        shutil.rmtree("/tmp/s22", ignore_errors=True)
        pg.set_input_files("#pick", synth.make_series("/tmp/s22", [0, 15, 60])); pg.wait_for_timeout(1000)
        pg.click("text=Load data"); ready(pg)
        def legacy():
            assert pg.evaluate("UIP.font") is None and abs(pg.evaluate("fz()") - 1.12) < 1e-9 and not pg.evaluate("'tips' in UIP") and pg.evaluate("document.querySelectorAll('.pnum:not([hidden])').length") >= 1
        step("an old saved value (font, tips/num false) is read: the removed options are ignored", legacy)
        def gear():
            pg.click("#np-set"); pg.wait_for_timeout(200); assert pg.is_visible("#uipset")
            assert "Text size" not in pg.inner_text("#uipset"), "no text size buttons any more"
            pg.check("input[name=uip-th][value=dark]", force=True); pg.wait_for_timeout(500)
            assert pg.evaluate("document.documentElement.dataset.theme") == "dark"
            saved = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.prefs'))"); print(saved)
            assert saved == {"theme": "dark", "v": 2, "tone": "slate", "tv": 2}, saved
        step("gear: theme, saved in localStorage (theme, pal)", gear)
        def reload():
            pg.reload(); pg.wait_for_timeout(2500)
            assert pg.evaluate("document.documentElement.dataset.theme") == "dark" and pg.evaluate("UIP.font") is None
        step("settings survive a reload", reload)
        def reset():
            pg.click("#np-set"); pg.wait_for_timeout(200)
            pg.check("input[name=uip-th][value=auto]", force=True); pg.wait_for_timeout(400)
            assert pg.evaluate("!document.documentElement.dataset.theme")
        step("back to defaults", reset)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
