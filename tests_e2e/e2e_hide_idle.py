# covers: mzlab/web/explore.js, mzlab/web/pannelli.js, mzlab/web/pbar.js, mzlab/web/azioni-barra.js, mzlab/web/app.css
"""Controls that cannot act are not shown: with one file the picker, the spectrum and map file menus, «Overlay files» and the «Subtract file» row are gone,
enlarge is only in the panel header and the work-area bar keeps its height; a second file (ticked) brings them back without a reload."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_hide_idle.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8833, wd="/tmp/wd_hid")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t15")]); ready(pg)
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("setTab('full',true)"); ready(pg)
        for sel in ["#np-chrom", "#np-spec", "#np-map"]: pg.click(sel); ready(pg)
        shown = lambda s: pg.evaluate("s=>[...document.querySelectorAll(s)].filter(x=>x.getBoundingClientRect().width>0).length", s)
        count = lambda s: pg.evaluate("s=>document.querySelectorAll(s).length", s)
        H = {}
        def hide(tag):
            pg.evaluate("setActive(E.panels.find(q=>q.type==='chrom'))"); ready(pg)
            H[tag] = pg.evaluate("document.getElementById('tools').getBoundingClientRect().height")
            assert shown("#fprev,#fsel,#fnext") == 0 and pg.evaluate("document.getElementById('g-file').hidden"), "picker visible"
            assert count(".pnl.spec [data-o=k]") == 0 and count(".pnl.spec [data-o=all]") == 0 and count(".pnl.spec .ovb") == 0, "spectrum file menu or overlay box drawn"
            assert count(".pnl.map [data-o=k]") == 0 and count(".pnl.map [data-a=mapnav]") == 0, "map file menu drawn"
            assert pg.evaluate("![...document.querySelectorAll('.corrm')].some(m=>/Subtract file/.test(m.textContent))"), "«Subtract file» row drawn"
        step("one file: picker, file menus, overlay box and subtract row are hidden", lambda: hide("one"))
        def enlarge():
            assert count("#pbar [data-a=max]") == 0, "enlarge in the panel bar"
            assert shown(".pnl.chrom .hd [data-a=max]") >= 1 and shown(".pnl.spec .hd [data-a=max]") >= 1
            assert count("#pbar .tbl") == 0 and count("#pbar [data-a=dl]") == 0 and shown(".pnl.chrom .hd [data-a=dl]") >= 1, "no text label in the bar; download is in the panel header"
            pg.click(".pnl.chrom .hd [data-a=max]"); wait_for_js(pg, "!!document.querySelector('.pnl.chrom.max')")
            pg.click(".pnl.chrom .hd [data-a=max]"); wait_for_js(pg, "!document.querySelector('.pnl.chrom.max')")
            pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='chrom');setActive(p);p.cv.focus()})()"); pg.keyboard.press("f"); wait_for_js(pg, "!!document.querySelector('.pnl.chrom.max')")
            pg.keyboard.press("f"); wait_for_js(pg, "!document.querySelector('.pnl.chrom.max')")      # key F stays
        step("enlarge: header only, key F stays, download beside it", enlarge)
        def two():
            drawer(pg); pg.click("#addf"); ready(pg)
            pg.set_input_files("#pick", [mz("B_FullMass-t60")]); ready(pg)
            pg.click("#opbtn"); wait_for_js(pg, "tabFiles('full').length===2", timeout=60000); ready(pg)
            pg.evaluate("setActive(E.panels.find(q=>q.type==='chrom'))"); ready(pg)
            assert shown("#fprev,#fsel,#fnext") == 3 and not pg.evaluate("document.getElementById('g-file').hidden"), "picker not back"
            assert pg.evaluate("document.getElementById('tools').getBoundingClientRect().height") == H["one"], ("bar height jumped", H["one"])
            assert pg.evaluate("(()=>{const q=s=>document.querySelector(s),o=[q('#fprev'),q('#fsel'),q('#fnext'),q('#np-chrom')];return o.every((x,i)=>!i||(o[i-1].compareDocumentPosition(x)&4)!==0)})()"), "keyboard order"
            assert count(".pnl.map [data-o=k]") == 1 and shown(".pnl.map [data-a=mapnav]") >= 1, "map file menu not back"
            assert pg.evaluate("[...document.querySelectorAll('.pnl.map .corrm')].some(m=>/Subtract file/.test(m.textContent))"), "«Subtract file» row not back"
        step("second file: picker, map menu and subtract row come back, bar height and order kept", two)
        def ticked():
            assert count(".pnl.spec [data-o=k]") == 0, "one file ticked: the spectrum still follows it"
            pg.evaluate("[...document.querySelectorAll('#flst input[type=checkbox][data-k]')].filter(x=>!x.checked).forEach(x=>x.click())"); ready(pg)
            wait_for_js(pg, "E.files.filter(f=>f.vis).length===2")
            assert count(".pnl.spec [data-o=k]") >= 1 and count(".pnl.spec [data-o=all]") >= 1, "spectrum menu and overlay box not back with two ticked"
            pg.evaluate("document.querySelector('#flst input[type=checkbox][data-k]').click()"); ready(pg)
            assert count(".pnl.spec [data-o=k]") == 0 and count(".pnl.spec [data-o=all]") == 0, "not hidden again with one ticked"
        step("two ticked: spectrum menu and overlay box back, one ticked: gone", ticked)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
