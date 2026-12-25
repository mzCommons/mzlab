"""Show as (panel-kind.js, action panel.kind): the active panel becomes a chromatogram, a spectrum or a map in the same place, with the same file; the menu ticks the kind of now; one undo gives the old panel back."""
# covers: mzlab/web/panel-kind.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_panel_kind.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8890, wd="/tmp/wd_panel_kind")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("window.__p0=E.panels.find(p=>p.type==='chrom'); setActive(window.__p0)")
        start = pg.evaluate("E.panels.map(p=>p.type).sort().join()")
        geo = lambda q: pg.evaluate(f"(()=>{{const p={q};return [p.x,p.w,p.h,p.k??(p.ks&&p.ks[0])]}})()")
        menu = lambda: pg.evaluate("(()=>{const p=E.active;const e=AZIONI.forContext({view:p.type,p,x:1,px:5,py:5,near:null}).find(i=>i.id==='panel.kind');return e&&e.sub().map(r=>[r.name,r.check])})()")
        def ticks():
            m = menu(); assert m and [n for n, c in m if c] == [pg.evaluate("I18N.t('ctx.kind.chrom')")], m
            assert [n for n, _ in m] == [pg.evaluate(f"I18N.t('ctx.kind.{k}')") for k in ("chrom", "spec", "map")]
        step("the menu lists the three kinds and ticks the chromatogram", ticks)
        def to_spec():
            g0 = geo("window.__p0"); n0 = pg.evaluate("E.panels.length")
            pg.evaluate("PANELKIND.switchTo(E.active,'spec')"); wait_for_js(pg, "E.active&&E.active.type==='spec'")
            assert pg.evaluate("E.panels.length") == n0 and pg.evaluate("E.panels.includes(window.__p0)") is False
            g1 = geo("E.active"); assert g1[:2] == g0[:2] and g1[3] is not None, (g0, g1)
            assert [n for n, c in menu() if c] == [pg.evaluate("I18N.t('ctx.kind.spec')")]
        step("chromatogram -> spectrum keeps place, width and file", to_spec)
        def to_map():
            pg.evaluate("PANELKIND.switchTo(E.active,'map')"); wait_for_js(pg, "E.active&&E.active.type==='map'")
        step("spectrum -> map", to_map)
        def same_kind():
            n0 = pg.evaluate("E.panels.length"); assert pg.evaluate("PANELKIND.switchTo(E.active,'map')") is None and pg.evaluate("E.panels.length") == n0
        step("the kind of now does nothing", same_kind)
        def undo():
            ids = lambda: pg.evaluate("E.panels.map(p=>p.type).sort().join()")
            now = ids(); pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"E.panels.map(p=>p.type).sort().join()!=={now!r}")
            pg.evaluate("HISTORY.undo()"); wait_for_js(pg, f"E.panels.map(p=>p.type).sort().join()==={start!r}")
            pg.evaluate("HISTORY.redo()"); wait_for_js(pg, f"E.panels.some(p=>p.type==='spec')&&E.panels.map(p=>p.type).sort().join()!=={start!r}")
        step("two undos give the chromatogram back, a redo shows the spectrum again", undo)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
