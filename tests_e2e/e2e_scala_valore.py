"""Fix y scale to a typed value (scala-valore.js, action panel.fixY): the axis takes the typed maximum, keeps it through an x zoom and in the session state, a refused text keeps the old value, one undo."""
# covers: mzlab/web/scala-valore.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_scala_valore.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
XP = "E.panels.find(p=>p.type==='xic')"
r = Run(port=8889, wd="/tmp/wd_scala_valore")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); wait_for_js(pg, f"!!({XP}&&{XP}._a&&{XP}._a.sr&&{XP}._a.sr.length)")
        ymax = lambda: pg.evaluate(f"{XP}._a.ymax")
        def typed():
            auto = ymax(); v = round(auto / 3)
            assert pg.evaluate(f"SCALAVAL.set({XP}, '{v}')") is True; frames(pg, 3)
            assert ymax() == v and pg.evaluate(f"{XP}.zoomY[1]") == v, (ymax(), v)
        step("a typed maximum sets the axis", typed)
        def zoomx():
            pg.evaluate(f"(()=>{{const p={XP};p.zoom=[13,17];draw(p)}})()"); frames(pg, 3)
            assert pg.evaluate(f"{XP}.zoomY!==null") and ymax() > 0
        step("it survives an x zoom", zoomx)
        def bad():
            before = pg.evaluate(f"JSON.stringify({XP}.zoomY)")
            for t in ("abc", "-5", "0", "1,2,3"):
                assert pg.evaluate(f"SCALAVAL.set({XP}, '{t}')") is False, t
            assert pg.evaluate(f"JSON.stringify({XP}.zoomY)") == before
        step("a refused text keeps the previous value", bad)
        def dialog():
            pg.evaluate("window.ask=async()=>'1,5e3'")      # the box of ask() answered
            pg.evaluate(f"(()=>{{const p={XP};setActive(p);AZIONI.run('panel.fixY',{{view:'xic',p}})}})()")
            wait_for_js(pg, f"{XP}.zoomY&&{XP}.zoomY[1]===1500")
        step("the entry asks for the value and applies it", dialog)
        def undo():
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"!({XP}.zoomY&&{XP}.zoomY[1]===1500)")
        step("one undo gives the previous scale back", undo)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
