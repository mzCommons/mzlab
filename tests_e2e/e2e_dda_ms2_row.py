"""MS2 row: above the Full Scan of a DDA trio, one button per precursor of the scan in m/z order, tied to the dots on the peaks.
A button and its dot open the same MS2 without zooming the Full Scan; the pointer on a dot lights its button; the count opens the list."""
# covers: mzlab/web/dda-marcatori.js, mzlab/web/dda.js, mzlab/web/app-data-toolbar.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("ddarow")
r = Run(port=9187, wd="/tmp/wddda_row")
TRIO = "(()=>{const s1=E.panels.find(p=>p.type==='spec'&&p.duo!=null),s2=s1&&E.panels.find(p=>p.id===s1.duo);return {s1,s2}})()"
STATE = """(()=>{const t=%s,D=DDA.ready(t.s1.k),row=t.s1._row,chips=[...row.querySelectorAll('.chip')];
  return {chips:chips.map(c=>+c.textContent),js:chips.map(c=>+c.dataset.j),pressed:chips.filter(c=>c.getAttribute('aria-pressed')==='true').map(c=>+c.dataset.j),
    hot:chips.filter(c=>c.classList.contains('hot')).map(c=>+c.dataset.j),open:D.idx.get(t.s2.sid),zoom:t.s1.zoom}})()""" % TRIO
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._row&&DDA.ready(t.s1.k)})()", 60000); ready(pg)
        kids = pg.evaluate("(async()=>{const t=" + TRIO + ",D=DDA.ready(t.s1.k);const [sid,k]=[...D.byParent].sort((a,b)=>b[1].length-a[1].length)[0];await DDA.selectMs2(t.s2,D.sid[k[0]],{zoom:false});return k})()")
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1._row.querySelectorAll('.chip').length===" + str(len(kids)) + "})()"); ready(pg)
        pg.evaluate("(()=>{const t=" + TRIO + ";t.s1.el.scrollIntoView({block:'center'})})()"); frames(pg, 4)
        def listed():
            s = pg.evaluate(STATE)
            assert sorted(s["js"]) == sorted(kids) and len(kids) > 1, (s, kids)
            assert s["chips"] == sorted(s["chips"]) and s["pressed"] == [s["open"]], s
        step("one button per precursor of the scan, in m/z order, the open one pressed", listed)
        def button():
            before = pg.evaluate(STATE)
            j = [v for v in before["js"] if v != before["open"]][-1]
            pg.click(f".ms2row .chip[data-j='{j}']")
            wait_for_js(pg, "(()=>{const s=" + STATE + ";return s.open===" + str(j) + "&&s.pressed[0]===" + str(j) + "})()"); ready(pg)
            assert pg.evaluate(STATE)["zoom"] == before["zoom"], (before, pg.evaluate(STATE))
        step("a button opens its MS2 and leaves the Full Scan as it is", button)
        def dot():
            s = pg.evaluate(STATE)
            j = [v for v in s["js"] if v != s["open"]][0]
            at = pg.evaluate("(j=>{const t=" + TRIO + ";const r=t.s1.cv.getBoundingClientRect(),b=t.s1._a.lbls.find(b=>b.fl===j);return {x:r.left+b.tx,y:r.top+b.ty-3}})", j)
            pg.mouse.move(at["x"], at["y"])
            wait_for_js(pg, "(()=>{const s=" + STATE + ";return s.hot.length===1&&s.hot[0]===" + str(j) + "})()", 5000)
            pg.mouse.click(at["x"], at["y"])
            wait_for_js(pg, "(()=>{const s=" + STATE + ";return s.open===" + str(j) + "&&s.pressed[0]===" + str(j) + "})()"); ready(pg)
        step("the pointer on a dot lights its button, a click opens the same MS2", dot)
        def count():
            pg.click(".ms2row .tag"); pg.wait_for_selector(".dw-pop [role=option]")
            assert pg.locator(".dw-pop [role=option]").count() == len(kids)
            pg.click(".ms2row .tag"); pg.wait_for_selector(".dw-pop", state="detached")
        step("the count opens the list of the scan and closes it again", count)
finally:
    r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -- " + s))
bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
for e in bad: print("ERR", e)
sys.exit(1 if any(s != "ok" for _, s in steps) or bad else 0)
