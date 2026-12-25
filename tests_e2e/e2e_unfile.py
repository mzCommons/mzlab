"""With a single file in the tab, the controls about showing several files are hidden (picker, overlay box) or disabled (layout, difference); with two they are back."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_unfile.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8832, wd="/tmp/wd_unf")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t15")]); pg.wait_for_timeout(1000)
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("setTab('full',true)"); pg.wait_for_timeout(600)
        for sel in ["#np-chrom", "#np-spec", "#np-map"]: pg.click(sel); pg.wait_for_timeout(1200)
        vis = lambda pg, s: pg.evaluate("s=>[...document.querySelectorAll(s)].map(x=>x.getBoundingClientRect().width>0)", s)
        dis = lambda s: pg.evaluate("s=>[...document.querySelectorAll(s)].map(x=>x.disabled)", s)
        def toolbar():
            assert pg.evaluate("document.getElementById('g-file').hidden") and not any(vis(pg, "#fprev,#fnext,#fsel")) and not pg.evaluate("!!document.querySelector('#fmode')"), vis(pg, "#fprev,#fnext,#fsel")        # no mode buttons any more; one file: nothing to walk through, so the picker is not shown
            assert pg.evaluate("E.browse")
        step("toolbar: picker hidden", toolbar)
        def panels():
            assert all(dis("[data-o=mode]")) and dis("[data-o=mode]"), dis("[data-o=mode]")
            assert all(pg.evaluate("s=>[...document.querySelectorAll(s)].map(x=>x.hidden)", "[data-o=mode]")), "one file: the layout selector is hidden, not just disabled"
            assert not pg.evaluate("!!document.querySelector('[data-o=all]')"), "one file: «Overlay files» is not drawn"
            assert all(dis("[data-o=ref]"))
        step("panels: layout hidden, overlay files gone, difference disabled", panels)
        def two():
            drawer(pg); pg.click("#addf"); pg.wait_for_timeout(500)
            pg.set_input_files("#pick", [mz("B_FullMass-t60")]); pg.wait_for_timeout(800)
            pg.click("#opbtn"); pg.wait_for_function("tabFiles('full').length===2", timeout=60000); pg.wait_for_timeout(1500)
            assert not any(dis("[data-o=mode],[data-o=ref]")) and not any(dis("#fprev,#fnext,#fsel")) and all(vis(pg, "#fprev,#fnext,#fsel"))      # with two files the picker is back and walks through them
        step("two files: picker back, everything enabled", two)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
