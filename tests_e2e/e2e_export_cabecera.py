"""The «# mzLab ...» line of an MS2 spectrum export carries the scan (precursor, activation, CE, RT, scan number, polarity); an MS1 spectrum the number of its scan; copy, CSV and xlsx share it."""
# covers: mzlab/web/provenienza.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
r = Run(port=8870, wd="/tmp/wd_exp_head")
try:
    with sync_playwright() as p:
        pg = r.page(p); D = synth("exp_head")
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2); pg.evaluate("setTab('full')"); ready(pg)
        pg.evaluate("(async()=>{const s2=E.panels.find(p=>p.level===2),s1=E.panels.find(p=>p.level===1&&p.type==='spec'),D=await DDA.get(s1.k);await DDA.selectMs2(s2,D.sid.at(-1));})(); 0")
        wait_for_js(pg, "!!E.panels.find(p=>p.level===2&&p._scan&&p._a)")
        h2 = pg.evaluate("(async()=>await PROV.tsv('a\\tb', {p:E.panels.find(p=>p.level===2), table:'plot'}))()")
        line = h2.split("\n")[0]; print(line)
        for k in ("precursor=", "rt=", "scan=", "polarity=", "table=plot"): assert k in line, (k, line)
        assert h2.split("\n")[1] == "a\tb", h2          # the two columns are untouched
        h1 = pg.evaluate("(async()=>await PROV.tsv('a\\tb', {p:E.panels.find(p=>p.level===1&&p.type==='spec'), table:'plot'}))()").split("\n")[0]
        assert "precursor=" not in h1 and "scan=" in h1, h1          # the number the MS2 beside it calls its parent
        no, i = pg.evaluate("(()=>{const p=E.panels.find(p=>p.level===1&&p.type==='spec'),d=p._a.data[0].d;return [d.no,(p.si??d.i0)+1]})()")
        assert f"scan={no}" in h1 and no != i, (h1, no, i)
        under = pg.evaluate("E.panels.find(p=>p.level===1&&p.type==='spec').el.textContent"); assert f"scan {no} ({i}/" in under, under
        c = pg.evaluate("JSON.stringify(PROV.ctx({p:E.panels.find(p=>p.level===2), table:'plot'}))")      # copy, CSV and xlsx all start from ctx
        assert '"precursor"' in c
finally:
    r.close(); r.report()
print("\nSTEPS\n  the header of an export has the scan: all its fields for MS2, its number for MS1: ok")
