"""B1: mass profile of each file (decimals, tolerance), the switch «High resolution» and the fallback to low resolution."""
# covers: mzlab/web/hr.js, mzlab/reader/profile.py
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, real_cuttings, load
step = steps = Steps()
D = synth("hrbase")
r = Run(port=8890, wd="/tmp/wdhr1")
FILES = lambda: "E.files.map(f=>[f.file,f.kind,f.prof1.hr,f.prof1.an,f.prof1.dec,f.prof2.hr,f.prof2.an,f.prof2.dec,f.instrument,f.dda,f.nce,f.hr_err||null])"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        # Test 1: Load HR files only
        load(pg, [D / "HR_DDA-Exploris-t30.mzML", D / "HR_DDA-Fusion-t30.mzML", D / "HR_broken-t30.mzML"], 4000, 5)
        def profiles():
            fl = {f[0]: f for f in pg.evaluate(FILES())}; print(sorted(fl))
            ex, fu, br = fl["HR_DDA-Exploris-t30.mzML#MS1"], fl["HR_DDA-Fusion-t30.mzML#MS2"], fl["HR_broken-t30.mzML#MS1"]
            assert ex[2] and ex[3] == "FTMS" and ex[4] == 4 and ex[5] and ex[7] == 4 and "Exploris" in ex[8] and ex[9] and ex[10], ex
            assert fu[2] and fu[3] == "FTMS" and (not fu[5]) and fu[6] == "ITMS" and fu[7] == 2 and "Fusion" in fu[8], fu
            assert br[2] and br[4] == 4 and br[11] is None, br                 # the broken file opens, with a profile, without error
        step("profiles: Exploris 4 decimals, Fusion MS2 in the ion trap 2, broken file opens", profiles)
        def hrjs():
            v = pg.evaluate("(()=>{const ex=E.files.find(f=>f.file.includes('Exploris')&&f.lv===1),fu=E.files.find(f=>f.file.includes('Fusion')&&f.lv===2);return [HR.prof(ex,1),HR.prof(fu,2),HR.tolDa(ex,300,1),HR.dec([ex],1),HR.label(ex)]})()"); print(v)
            assert v[0]["hr"] and v[0]["dec"] == 4 and v[0]["tol"] == 5 and v[0]["unit"] == "ppm"
            assert v[1]["dec"] == 2 and not v[1]["hr"] and v[3] == 4 and "Exploris" in v[4] and "R 45" in v[4] and "DDA" in v[4], v
        step("HR.prof / tolDa / dec / label", hrjs)
        def gear():
            pg.click("#np-set"); pg.wait_for_timeout(300)
            assert "Spectral libraries" not in pg.inner_text("#uipset"), "the libraries have their own menu in the toolbar"
            assert "ppm" in pg.inner_text("#uipset")           # the group «Data and calculation» is flat: its controls show without a click
            pg.fill("#uip-ppm", "8"); pg.dispatch_event("#uip-ppm", "change"); pg.fill("#uip-hdec", "5"); pg.dispatch_event("#uip-hdec", "change"); pg.wait_for_timeout(300)
            v = pg.evaluate("(()=>{const ex=E.files.find(f=>f.file.includes('Exploris')&&f.lv===1);return [HR.prof(ex,1),JSON.parse(localStorage.getItem('mzlab.prefs'))]})()"); print(v)
            assert v[0]["tol"] == 8 and v[0]["dec"] == 5 and v[1]["hrPpm"] == 8 and v[1]["hrDec"] == 5 and "hr" not in v[1]
            pg.keyboard.press("Escape")   # the settings dialog covers the gear: Escape closes it; pg.wait_for_timeout(300)
        step("gear: «Masses» row (ppm, decimals) changes the profile and is saved", gear)
        def notice():
            pg.evaluate("HR.notice([{file:'prova.mzML',label:'prova',hr_err:'ValueError: prova'}])"); pg.wait_for_timeout(200)
            t = pg.inner_text("#qnote"); print(t)
            assert "High resolution not available for prova: opened as low resolution" in t
        step("fallback notice (once per file)", notice)
        def reload():
            saved(pg); pg.reload(); wait_for_js(pg, "typeof E !== 'undefined' && E.files.length >= 5", 90000); ready(pg)
            v = pg.evaluate("[E.files.length,HR.prof(E.files.find(f=>f.file.includes('Exploris')),1).dec]"); assert v[0] >= 5 and v[1] == 5, v
        step("after a reload the profiles are back", reload)
        
        # Test mix loading
        def test_mix():
            drawer(pg); pg.click("#addf"); pg.wait_for_timeout(500)
            pg.set_input_files("#pick", [D / "B_FullMass-t0.mzML"])
            pg.wait_for_timeout(500)
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && !document.querySelector('#hrmix').hidden", 30000)          # LR and HR in the table: the open world (HR) stays, the LR file is set aside
            assert pg.evaluate("ST.files.find(f => f.name === 'B_FullMass-t0.mzML').use") is False and pg.evaluate("OPENNOW.world()") is True
            assert pg.get_attribute("#hrmix-lr", "hidden") is None and pg.get_attribute("#hrmix-hr", "hidden") is not None, "one «Switch» button"
            pg.evaluate("document.querySelector('#hrmix-lr').click()")             # «Switch to low resolution» replaces the open files: no refusal, no second dialog
            pg.wait_for_function("E.files.filter(f => !f.gone).length === 1 && E.files.find(f => !f.gone).file.includes('B_FullMass-t0.mzML')", timeout=60000); ready(pg)
            v = pg.evaluate("E.files.filter(f => !f.gone).map(f=>f.file)")
            assert len(v) == 1 and "B_FullMass-t0.mzML" in v[0]
        step("mix LR and HR: the LR file is set aside and «Switch» replaces the open files", test_mix)
    r.close()
    cuts = real_cuttings()
    if cuts:                                                  # the real Orbitrap cuttings (private data repository), in a clean session
        r = Run(port=8891, wd="/tmp/wdhr2")
        with sync_playwright() as p:
            pg = r.page(p)
            def real():
                load(pg, cuts, 4000, 2 * len(cuts), settle=6000)
                fl = pg.evaluate(FILES()); print([(x[0], x[2], x[4], x[6], x[7]) for x in fl])
                assert len(fl) == 2 * len(cuts) and all(x[2] and x[4] == 4 and x[11] is None for x in fl if x[1] == "full"), fl        # generic properties only: opens, high resolution, 4 decimals
                assert any(x[6] == "FTMS" for x in fl)
            step("the real Orbitrap cuttings (if present): open, high resolution, 4 decimals", real)
        r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
