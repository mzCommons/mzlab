"""One undo step for each display option of a plot (visualizza.js spec.display) and for "show only this file" (lista-file.js files.solo): typed top of the intensity axis and Reset,
"Normalize to 100 %", decimals in high resolution, TIC background subtraction, MS2 triangles; the panel closed before a file left for good comes back with its traces."""
# covers: mzlab/web/visualizza.js, mzlab/web/tic-fondo-ui.js, mzlab/web/lista-file.js, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_undo_display.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8944, wd="/tmp/wd_undo_display")
SP, CH = ("E.panels.find(q=>q.type==='%s')" % t for t in ("spec", "chrom"))
try:
    with sync_playwright() as p:
        def load(pg, *names):
            pg.set_input_files("#pick", [str(EX / n) for n in names]); pg.click("#opbtn"); ready(pg)
            wait_for_js(pg, f"!!({SP}&&{SP}._a)"); ready(pg); pg.evaluate("HISTORY.clear()")
        n = lambda: pg.evaluate("HISTORY.stack.v.length")
        def undo(): pg.evaluate("HISTORY.undo()"); ready(pg)
        def redo(): pg.evaluate("HISTORY.redo()"); ready(pg)
        def once(expr, change, after):
            """The change is one step; undo and redo give back the values."""
            pg.evaluate("HISTORY.clear()"); before = pg.evaluate(expr); change(); ready(pg)
            assert n() == 1, f"{n()} steps"; assert pg.evaluate(expr) == after, pg.evaluate(expr)
            undo(); assert pg.evaluate(expr) == before, f"undo: {before} -> {pg.evaluate(expr)}"
            redo(); assert pg.evaluate(expr) == after, f"redo: {pg.evaluate(expr)}"
        pg = r.page(p); load(pg, "FullScan-0min.mzML", "FullScan-30min.mzML")
        def top():
            box = f"{SP}.el.querySelector('.sp-pop')"
            pg.evaluate(f"specParams({SP},{SP}.el.querySelector('.hd button'))")
            def typed(): pg.evaluate(f"(()=>{{const i={box}.querySelector('[data-s=ymaxFix]');i.value='12345';i.dispatchEvent(new Event('change'))}})()")
            once(f"{SP}.ymaxFix||null", typed, 12345)
            assert pg.evaluate(f"!{box}"), "a box of options that shows old values closes"
            pg.evaluate(f"specParams({SP},{SP}.el.querySelector('.hd button'))")
            once(f"{SP}.ymaxFix||null", lambda: pg.evaluate(f"{box}.querySelector('[data-s=reset]').click()"), None)
        step("spectrum: typed top of the intensity axis and Reset", top)
        def option(panel, label):
            """Changes a control of the display panel, as the drawer draws it."""
            return pg.evaluate("""([panel,label])=>{const p=eval(panel),b=document.createElement('div');document.body.append(b);DISP.panel(b,p);
              const l=[...b.querySelectorAll('label')].find(x=>x.textContent.includes(label)),c=l.querySelector('input,select');
              if(c.type==='checkbox')c.checked=!c.checked;else c.value='5';c.dispatchEvent(new Event('change'));b.remove()}""", [panel, label])
        step("chromatogram: Normalize to 100 %", lambda: once(f"!!{CH}.norm100", lambda: option(CH, "Normalize to 100"), True))
        def background():
            on = f"!!({CH}.ticbg&&{CH}.ticbg.on)"
            press = lambda: pg.evaluate(f"import('./static/tic-fondo-ui.js').catch(()=>import('./tic-fondo-ui.js')).then(m=>m.press({CH}))")
            once(on, press, True)
        step("chromatogram: TIC background subtraction", background)
        def names():
            """A file leaves for good between the close of a panel and its undo: the ticks go by name, not by place."""
            pg.evaluate("E.files.forEach(f=>{f.vis=true});renderFileList();redrawAll()"); ready(pg); pg.evaluate("HISTORY.clear()")
            pg.evaluate("removeFile(E.files[0])"); wait_for_js(pg, "E.files[0].gone===true")
            pg.evaluate("closeAllPanels()"); wait_for_js(pg, "E.files.length===1 && HISTORY.stack.v.length===1", 20000)
            undo(); assert pg.evaluate("E.files.map(f=>f.vis)") == [True], "the file left is ticked"; wait_for_js(pg, f"!!({CH}&&{CH}._a&&{CH}._a.sr.length===1)")
        step("a closed panel comes back with its traces after a file left for good", names)
        r.b.close(); pg = r.page(p); load(pg, "HRMS-0min.mzML", "HRMS-10min.mzML")
        step("high resolution: decimals in the display panel", lambda: once("UIP.hrDec", lambda: option(SP, "ecimals"), 5))
        step("the MS2 triangles", lambda: once(f"!!{CH}.ms2tri", lambda: pg.evaluate(f"import('./static/dda-elenco.js').catch(()=>import('./dda-elenco.js')).then(()=>DDAELENCO.flip({CH}))"), not pg.evaluate(f"!!{CH}.ms2tri")))
        def solo():
            shape = "JSON.stringify([E.tab,E.files.map(f=>!!f.vis),[...E.panels].sort((a,b)=>a.y-b.y).map(q=>[q.type,q.tab,q.k,q.level,q.zoom])])"
            pg.evaluate(f"(()=>{{const p={CH};p.zoom=[p._a.full[0]+1,p._a.full[1]-1];draw(p)}})()"); ready(pg)
            pg.evaluate("HISTORY.clear()"); before = pg.evaluate(shape)
            pg.evaluate("soloFile(E.files.find(f=>f.kind==='ms2'&&!f.vis)||E.files.find(f=>f.kind==='ms2'))"); ready(pg); after = pg.evaluate(shape); assert after != before and n() == 1, n()
            undo(); assert pg.evaluate(shape) == before, f"{before} -> {pg.evaluate(shape)}"
            redo(); got = pg.evaluate(shape); assert got == after, f"redo {after} -> {got}"
            pg.evaluate("HISTORY.clear()"); pg.evaluate("fileViewDo(()=>{E.files[0].label='zz'})"); t = pg.evaluate("E.tab"); undo(); assert pg.evaluate("E.tab") == t
        step("show only this file: ticks, tab, panels and zoom are one step", solo)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
