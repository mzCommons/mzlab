"""Prompt 2, block 2: header of the chromatogram in one row with the Parameters popover and chips, legend inside the graph (none with one file),
no icons in the tabs (the tooltip of a tab shows Q1 -> q2 -> Q3), TIP_DELAY, whole file row clickable, gentle zoom line on the axes."""
# covers: mzlab/web/arrange.js, mzlab/web/layout.js, mzlab/web/pannelli.js, mzlab/web/tooltip.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_blocco2.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
CH = "E.panels.find(p=>p.type==='chrom'&&p.tab==='full')"
SPEC = "E.panels.find(p=>p.type==='spec'&&p.tab==='full')"
r = Run(port=8878, wd="/tmp/wd78")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000})
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15"), mz("B_FullMass-t60")]); pg.wait_for_selector("text=Load data")
        pg.click("text=Load data"); ready(pg)
        def header():
            h = pg.evaluate(f"(()=>{{const p={CH},hd=p.el.querySelector('.hd').getBoundingClientRect();return [hd.height,p.el.querySelector('.cpop').hidden,!!p.el.querySelector('[data-o=kind]'),p.el.querySelector('.ttl').offsetParent===null]}})()"); print(h)
            assert h[0] < 46 and h[1] and h[2] and h[3], h          # one row, popover closed, the kind menu is the title
            pg.click(".pnl.chrom [data-a=cpar]"); wait_for_js(pg, f"!{CH}.el.querySelector('.cpop').hidden")
            assert pg.evaluate(f"!{CH}.el.querySelector('.cpop').hidden")
            pg.fill(".pnl.chrom [data-o=mz0]", "150"); pg.press(".pnl.chrom [data-o=mz0]", "Tab"); pg.fill(".pnl.chrom [data-o=mz1]", "300"); pg.press(".pnl.chrom [data-o=mz1]", "Tab"); wait_for_js(pg, f"{CH}.el.querySelector('[data-a=cpar]').classList.contains('on') && !!{CH}.el.querySelector('[data-a=rngx]')")
            on = pg.evaluate(f"[{CH}.el.querySelector('[data-a=cpar]').classList.contains('on'), !!{CH}.el.querySelector('[data-a=rngx]')]"); print(on); assert on == [True, True], "the Range button is accented and has its ×"
            pg.mouse.click(5, 300); wait_for_js(pg, f"{CH}.el.querySelector('.cpop').hidden"); assert pg.evaluate(f"{CH}.el.querySelector('.cpop').hidden"), "closes on a click outside"
            pg.evaluate(f"(()=>{{const p={CH};p.mz0=p.mz1=null;ctl(p);draw(p)}})()")
        step("2.1: one-row header, Range popover, accented button", header)
        def legend():
            pg.evaluate("E.files.forEach(f=>{f.vis=true});syncBrowse();redrawAll()"); wait_for_js(pg, f"[...{CH}.leg.children].filter(x=>!x.classList.contains('cmp-grad')).length===3")
            g = pg.evaluate(f"(()=>{{const p={CH},l=p.leg.getBoundingClientRect(),c=p.cv.getBoundingClientRect();return [l.top>=c.top,l.bottom<=c.bottom,l.right<=c.right,[...p.leg.children].filter(x=>!x.classList.contains('cmp-grad')).length]}})()"); print(g)
            assert g[0] and g[1] and g[2] and g[3] == 3, g
            pg.evaluate("E.files.forEach((f,i)=>{f.vis=i===0});redrawAll()"); wait_for_js(pg, f"{CH}.leg.children.length===0")
            assert pg.evaluate(f"{CH}.leg.children.length") == 0 and not pg.evaluate(f"{CH}.leg.offsetParent"), "one file: no legend"
            pg.evaluate("E.files.forEach(f=>{f.vis=true});syncBrowse();redrawAll()"); wait_for_js(pg, f"[...{CH}.leg.children].filter(x=>!x.classList.contains('cmp-grad')).length===3")
        step("2.1/2.4: legend inside the graph, none with one file", legend)
        def below():
            pg.evaluate(f"{SPEC}.el.scrollIntoView({{block:'center'}})"); frames(pg, 2)
            g = pg.evaluate(f"(()=>{{const p={SPEC},l=p.leg.getBoundingClientRect(),c=p.cv.getBoundingClientRect();return [l.bottom<=c.bottom+1,l.top>c.bottom-30,l.width>60,getComputedStyle(p.leg).position]}})()"); print(g)
            assert g[0] and g[1] and g[2] and g[3] == "absolute", g          # width > 60 px: the English line «scan 786/1111» is 78 px; the scan line is on the row of the x axis title
        step("2.4: scan line on the row of the x axis title", below)
        def tabs():
            assert pg.evaluate("document.querySelectorAll('#flst .qi').length") == 0, "no icons in the file list"
            pg.evaluate("scrollTo(0, 0)"); hold(pg, 300)      # a scroll event would cancel the pending tooltip
            b = pg.locator("#flst .fgh[data-gt=full]"); b.hover(); hold(pg, 500)
            assert pg.evaluate("document.querySelector('#qtip').hidden"), "not yet at 0.5 s"
            hold(pg, 800); t = pg.inner_text("#qtip"); print(t[:120].replace("\n", " | "))
            assert not pg.evaluate("document.querySelector('#qtip').hidden") and "MS1" in t, t      # the group header carries a short phrase naming the experiment (the Q1-q2-Q3 scheme is in the type help)
            assert pg.evaluate("TIP_DELAY") == 850
        step("2.3/2.5: no icons, tab label names the experiment after TIP_DELAY (850 ms)", tabs)
        def rows():
            drawer(pg); pg.evaluate("E.cur=E.files.find(f=>f.kind==='full').k;renderFileList()")
            pg.locator("#flst .fl[data-k] .pol").nth(2).click(); wait_for_js(pg, "E.cur===tabFiles('full')[2].k")
            c = pg.evaluate("E.cur"); assert c == pg.evaluate("tabFiles('full')[2].k"), c
            box = pg.locator("#flst .fl").nth(1).bounding_box(); pg.mouse.click(box["x"] + box["width"] - 3, box["y"] + 3); wait_for_js(pg, "E.cur===tabFiles('full')[1].k")
            assert pg.evaluate("E.cur") == pg.evaluate("tabFiles('full')[1].k")
        step("2.6: the whole row of a file selects it", rows)
        def axis():
            pg.evaluate(f"{CH}.el.scrollIntoView({{block:'center'}})"); frames(pg, 2)
            q = pg.evaluate(f"(()=>{{const p={CH},c=p.cv.getBoundingClientRect(),a=p._a;return {{l:c.left,t:c.top,x:c.left+a.X(10),yb:c.top+a.H-20,x2:c.left+a.X(13),H:a.H}}}})()")
            pg.mouse.move(q["x"], q["yb"]); wait_for_js(pg, f"!{CH}.el.querySelector('.zl').hidden && {CH}.el.querySelector('.zl').classList.contains('hint')")
            assert pg.evaluate(f"!{CH}.el.querySelector('.zl').hidden && {CH}.el.querySelector('.zl').classList.contains('hint')"), "hint strip over the numbers"
            pg.mouse.down(); pg.mouse.move(q["x2"], q["yb"], steps=6)
            t = pg.evaluate(f"({CH}.el.querySelector('.zl').dataset.v)"); print(t); assert t.startswith("RT ") and "min" in t, t
            bw = pg.evaluate(f"getComputedStyle({CH}.el.querySelector('.zl')).height"); assert bw == "16px", bw
            pg.screenshot(path=SH + "b2_axis.png"); pg.mouse.up(); wait_for_js(pg, f"!!{CH}.zoom")
            assert pg.evaluate(f"!!{CH}.zoom")
        step("2.2: thin line with band and values on the axis", axis)
        pg.screenshot(path=SH + "b2_full.png")
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s_ in steps: print(" ", s_)
r.report()
