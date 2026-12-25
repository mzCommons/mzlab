"""Isotope pattern of a metal complex typed in the formula dialog (Zn(HCOO)(CH3CN)2, nested groups, an element outside the 14 of the small table):
the pattern is drawn, and an unreadable formula gives a visible message, never an empty result. Synthetic data only."""
# covers: mzlab/web/spettro.js, mzlab/web/tables.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_iso_formula_metal.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("isometal")
r = Run(port=8976, wd="/tmp/wd_isometal")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1400})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        sp = pg.evaluate("(()=>{const s=E.panels.find(q=>q.type==='spec'&&q._a&&q._a.hrp);return s?s.id:null})()"); assert sp is not None
        ask = lambda t: (pg.evaluate(f"void isoAsk(E.panels.find(q=>q.id=={sp}))"), pg.wait_for_selector("#isodlg[open]"), pg.fill("#isodlg [data-k=f]", t), pg.click("#isodlg [data-k=go]"))      # the form of the isotope pattern (iso-form.js)
        def metal():
            ask("Zn(HCOO)(CH3CN)2 [M]+")
            pg.wait_for_function(f"(()=>{{const s=E.panels.find(q=>q.id=={sp});return !!s.iso}})()", timeout=15000)
            v = pg.evaluate(f"(()=>{{const s=E.panels.find(q=>q.id=={sp});return s.iso.formula+' '+s.iso.ad}})()")
            assert v == "C5H7N2O2Zn [M]+", v
            wait_for_js(pg, f"E.panels.find(q=>q.id=={sp}).el.innerText.includes('theoretical')")
        step("Zn(HCOO)(CH3CN)2 gives its pattern (Hill formula C5H7N2O2Zn)", metal)
        def bad():
            pg.evaluate(f"(()=>{{E.panels.find(q=>q.id=={sp}).iso=null}})()")
            ask("Zn)HCOO [M]+")      # a group closed before it opens; an open group, «Zn(HCOO», is read since the formulas are read while they are typed
            pg.wait_for_function("(()=>{const t=document.querySelector('#asktxt');return !!t&&t.innerText.trim().length>3&&!!t.offsetParent||[...document.querySelectorAll('dialog[open]')].some(d=>/Cannot calculate|parenthes|read/i.test(d.innerText))})()", timeout=15000)
            assert not pg.evaluate(f"E.panels.find(q=>q.id=={sp}).iso")
        step("an unreadable formula says why and draws nothing", bad)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
