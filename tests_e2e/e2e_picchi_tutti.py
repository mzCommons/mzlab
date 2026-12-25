"""Automatic integration in all panels (area-copia.js, action peaks.modeAll): one palette command sets the tool of every chromatogram, XIC and MRM panel; one undo step puts all back."""
# covers: mzlab/web/area-copia.js, mzlab/web/commands.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_picchi_tutti.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
XPS = "E.panels.filter(p=>p.type==='xic')"
r = Run(port=8887, wd="/tmp/wd_picchi_tutti")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data"); ready(pg)
        for m in (364.4, 380.4):
            pg.evaluate(f"addPanel('xic',{{traces:[{{id:E.seq++,mz:{m},w:0.5,label:'m/z {m}'}}]}})")
        wait_for_js(pg, f"{XPS}.length===2&&{XPS}.every(p=>p._a&&p._a.sr&&p._a.sr.length)")
        modes = lambda: pg.evaluate(f"{XPS}.map(p=>p.imode||null)")
        run = lambda: pg.evaluate(f"(()=>{{const p={XPS}[0];setActive(p);AZIONI.run('peaks.modeAll',{{view:'xic',p}})}})()")
        name = lambda: pg.evaluate(f"(()=>{{const p={XPS}[0];return AZIONI.get('peaks.modeAll').name({{view:'xic',p}})}})()")
        def prep():
            pg.evaluate(f"{XPS}.forEach(p=>{{p.imode=null}})")
            assert name() == pg.evaluate("I18N.t('int.all.on')")
        step("the entry says «on» while a panel is not automatic", prep)
        def on():
            run(); assert modes() == ["auto", "auto"], modes()
            assert name() == pg.evaluate("I18N.t('int.all.off')")
            assert pg.evaluate(f"{XPS}.every(p=>p.cv.style.cursor==='cell')")
        step("on: both panels switch to automatic integration", on)
        def undo():
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"{XPS}.every(p=>!p.imode)"); assert modes() == [None, None]
            pg.evaluate("HISTORY.redo()"); wait_for_js(pg, f"{XPS}.every(p=>p.imode==='auto')")
        step("one undo puts both back, one redo sets both", undo)
        def off():
            run(); assert modes() == [None, None], modes()
        step("off: the same command switches both off", off)
        def palette():
            assert pg.evaluate("AZIONI.get('peaks.modeAll').group") == "disp"      # barra.js lists the actions of this group in the palette
        step("registered in the palette group", palette)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
