"""What 100 % is on the spectrum (SPEC-NORM-MODES): radio choice in the parameters popover, greyed out in absolute intensity; the largest peak of the
scan, of the view or of all the scans shown; the peak table follows; the choice is kept in the panel state."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_spettro_norm.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8986, wd="/tmp/wd_norm")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t10")])
        pg.click("text=Load data"); ready(pg)
        SP = "E.panels.find(p=>p.type==='spec')"
        wait_for_js(pg, f"{SP} && {SP}._a")
        # the spectrum in %: the base peak of the scan is exactly 100; a peak of another size is below
        top = f"(async()=>{{await draw({SP}); const d={SP}._a.data[0].d; return [Math.max(...d.y), Math.max(...(d.y0||d.y))]}})()"
        def absolute():
            pg.evaluate(f"{SP}.rel=false"); bar(pg, ".pnl.spec", "par"); wait_for_js(pg, f"!!{SP}.el.querySelector('.sp-pop [data-s=nrm]')")
            assert pg.evaluate(f"[...{SP}.el.querySelectorAll('.sp-pop [data-s=nrm]')].every(i=>i.disabled)"), "greyed out in absolute intensity"
            assert pg.evaluate(f"!!{SP}.el.querySelector('.sp-pop fieldset[title]')"), "the reason is there"
        step("absolute axis: the choices are greyed out with a reason", absolute)
        def scan():
            pg.evaluate(f"{SP}.el.querySelector('.sp-pop').remove(); {SP}.rel=true; draw({SP})"); wait_for_js(pg, f"{SP}._a")
            bar(pg, ".pnl.spec", "par"); wait_for_js(pg, f"!!{SP}.el.querySelector('.sp-pop [data-s=nrm]')")
            assert pg.evaluate(f"[...{SP}.el.querySelectorAll('.sp-pop [data-s=nrm]')].map(i=>i.value).join()") == "auto,scan,view,all"
            m = pg.evaluate(top); assert abs(m[0] - 100) < 1e-6, m
        step("default: the largest peak of the scan is 100", scan)
        def view():
            pg.evaluate(f"{SP}.zoom=[{SP}._a.x0+40,{SP}._a.x1-40]")
            pg.click(".pnl.spec .sp-pop [data-s=nrm][value=view]"); wait_for_js(pg, f"{SP}.nrm==='view'")
            wait_for_js(pg, f"(async()=>{{await draw({SP}); const z={SP}.zoom, d={SP}._a.data[0].d; let m=0; d.y.forEach((v,i)=>{{if(d.mz[i]>=z[0]&&d.mz[i]<=z[1]&&v>m)m=v}}); return Math.abs(m-100)<1e-6}})()")
        step("view: the largest peak in the window is 100", view)
        def table():
            pg.evaluate(f"(async()=>{{{SP}.zoom=null; {SP}.si=null; E.browse=false; E.files.forEach(f=>f.vis=true); {SP}.all=true; ctl({SP}); await draw({SP})}})()")
            n = pg.evaluate(f"{SP}._a.data.length"); assert n == 2, ("two scans drawn", n)
            two = "(async()=>{await draw(%s); return %s._a.data.map(x=>Math.max(...x.d.y))})()" % (SP, SP)
            pg.click(".pnl.spec .sp-pop [data-s=nrm][value=scan]"); wait_for_js(pg, f"{SP}.nrm==='scan'")
            m = pg.evaluate(two); assert all(abs(v - 100) < 1e-6 for v in m), ("each scan has its own 100", m)
            pg.click(".pnl.spec .sp-pop [data-s=nrm][value=all]"); wait_for_js(pg, f"{SP}.nrm==='all'")
            m = pg.evaluate(two); assert abs(max(m) - 100) < 1e-6 and min(m) < 99.9, ("one scale: the weaker scan stays below 100", m)
        step("all scans: one scale, the weaker scan stays below 100", table)
        def save():
            pg.evaluate("uiSave(true)"); wait_for_js(pg, "JSON.stringify(NB.ui||{}).includes('\"nrm\":\"all\"')")
        step("the session keeps the choice", save)
        def back():
            pg.click(".pnl.spec .sp-pop [data-s=nrm][value=auto]"); wait_for_js(pg, f"!{SP}.nrm")
        step("automatic again", back)
        step("state is coherent", lambda: pg.evaluate("STATO.verifica()") == [] or (_ for _ in ()).throw(AssertionError("stato")))
    errs = [e for e in r.errs if not (e[0].startswith("console") and ("GL" in str(e[1]) or "sandbox" in str(e[1])))]
    steps.append(("no browser errors", "ok" if not errs else "FAIL " + str(errs[:3])))
finally:
    r.close()
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
