"""Sample table (types, roles, standards with concentration), a .dam opened with the data files and the MRM integration of every file."""
# covers: mzlab/web/xlsx.js
import json, sys, os, shutil; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
tmp = Path("/tmp/e15"); shutil.rmtree(tmp, ignore_errors=True); tmp.mkdir()
for n, src in [("Std_1ppm", "B_MRM-t0"), ("Std_5", "B_MRM-t0"), ("std_10mgL", "B_MRM-t0"), ("blank_MRM", "B_MRM-t0"), ("B_MRM-t15", "B_MRM-t0"), ("B_FullMass-t0", "B_FullMass-t0")]:
    shutil.copy(mz(src), tmp / f"{n}.mzML")
MDAM = DAM.parent / "Lab_inq_MRM_Flufe.dam"
r = Run(port=8815, wd="/tmp/wd15")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def empty():
            assert pg.locator("#opbtn").count() == 0, "no «Load data»: the files open as soon as they are read"
            assert "Load at least" not in pg.inner_text("#start")
        step("no load button with no file, no message", empty)
        pg.set_input_files("#pick", [str(MDAM)] + [str(tmp / f) for f in sorted(os.listdir(tmp))]); pg.wait_for_timeout(1800)
        pg.screenshot(path=SH + "151_start.png")
        def conc_rows(): return pg.evaluate("[...document.querySelectorAll('#flist [data-k=conc]:not([disabled])')].map(x => ST.files[+x.dataset.i].name).sort()")
        def row(name, sel): return pg.locator("#flist tr", has=pg.locator(f".ldname[title='{name}.mzML']")).locator(sel)
        def layout():
            t = pg.inner_text("#flist")
            assert "Experiment" in t and "Role" in t and "Conc." in t and "EMS" not in t and "Q1" not in t, t
            assert "Full Scan" in t and "MRM" in t
            ty = pg.evaluate("ST.files.map(f=>[f.name,f.type,f.conc,f.time])"); d = {n: (a, b, c) for n, a, b, c in ty}
            assert d["Std_1ppm.mzML"][:2] == ("standard", 0.001) or d["Std_1ppm.mzML"][:2] == ("standard", 1), d   # ppm -> mg/L (default unit)
            assert d["Std_5.mzML"][:2] == ("standard", 5) and d["std_10mgL.mzML"][:2] == ("standard", 10), d
            assert d["blank_MRM.mzML"][0] == "blank" and d["B_MRM-t15.mzML"][:1] == ("sample",) and d["B_MRM-t15.mzML"][2] == 15, d
            en = pg.evaluate("[...document.querySelectorAll('#flist input[data-k=conc]')].map(x=>[x.disabled,x.value])")
            assert any(not e[0] and e[1] == "5" for e in en), en
            # the concentration is typed on the standards only
            std = conc_rows(); assert std == ["Std_1ppm.mzML", "Std_5.mzML", "std_10mgL.mzML"], std
            assert pg.locator("#cunit").count() == 1
        step("columns, types and concentrations guessed from the name", layout)
        def routing():
            t = pg.inner_text("#mlist"); assert MDAM.name in t and "MRM, 2 transitions" in t, t
            assert pg.inner_text("#unopen").split("\n")[0] == f"Method loaded: {MDAM.name}", pg.inner_text("#unopen")
            assert MDAM.name not in pg.inner_text("#flist") and pg.locator("#mlist .chip").count() == 1 and pg.locator("#flist table").count() == 1
        step("a .dam opened with the data files is loaded as a method, not as a sample", routing)
        pg.click("#samptab"); pg.wait_for_selector("#flist table", state="visible")      # the first file is already open: the table is one click away
        def conc_rules():
            row("B_FullMass-t0", "select[data-k=type]").select_option("standard"); pg.wait_for_timeout(100)
            assert "B_FullMass-t0.mzML" in conc_rows() and pg.evaluate("ST.files.find(f=>f.name==='B_FullMass-t0.mzML').conc") is None, "a standard asks for its concentration and gets no invented one"
            row("B_FullMass-t0", "select[data-k=type]").select_option("sample"); pg.wait_for_timeout(100); assert "B_FullMass-t0.mzML" not in conc_rows()
            for n in ("Std_1ppm", "Std_5", "std_10mgL"): row(n, "[data-k=use]").uncheck()
            wait_for_js(pg, "!document.querySelector('#cunit')"); assert pg.locator("#flist input[data-k=conc]").count() == 0 and "Conc." not in pg.inner_text("#flist"), pg.inner_text("#flist")[:200]
            for n in ("Std_1ppm", "Std_5", "std_10mgL"): row(n, "[data-k=use]").check()
            wait_for_js(pg, "document.querySelectorAll('#cunit').length === 1")
        step("concentration and unit only for standards", conc_rules)
        def size():
            fs = pg.evaluate("parseFloat(getComputedStyle(document.querySelector('#start')).fontSize)"); assert fs >= 15, fs
        step("font +2pt", size)
        def unit_change():
            pg.select_option("#cunit", "ugl"); pg.wait_for_timeout(200)
            v = pg.evaluate("ST.files.find(f=>f.name==='Std_5.mzML').conc"); assert v == 5000, v
            pg.select_option("#cunit", "mgl")
        step("unit selector converts the concentrations", unit_change)
        def molar():
            LIST = "['Std_1ppm','Std_5','std_10mgL'].map(n => ST.files.find(f => f.name === n + '.mzML').conc)"
            is_now = lambda want: wait_for_js(pg, f"JSON.stringify({LIST}) === '{json.dumps(want, separators=(',', ':'))}'")
            def typed(v): c = row("Std_5", "input[data-k=conc]"); c.fill(v); c.press("Enter")
            assert pg.locator("#cunit option").all_inner_texts() == ["mg/L", "µg/L", "ng/L", "g/L", "nM", "µM", "mM"]
            was = pg.evaluate(LIST)
            pg.select_option("#cunit", "nm"); is_now([None, None, None])      # a mass read from a name is never written as nM
            cell = row("Std_5", "input[data-k=conc]")
            assert cell.get_attribute("placeholder") == "5 mg/L" and "nM" in cell.get_attribute("title")
            pg.evaluate("() => { document.activeElement.blur(); pullOpen(); }")
            assert pg.input_value("#cunit") == "nm", "the unit picked stays"
            typed("700"); is_now([None, 700, None])
            pg.select_option("#cunit", "um"); is_now([None, 0.7, None])
            pg.select_option("#cunit", "mgl"); is_now([was[0], 0.7, was[2]])      # the masses of the names are back, the typed number takes the unit picked
            typed("5"); is_now(was)
            pg.evaluate("document.activeElement.blur()")      # the table does not follow the open files while a cell has the focus
        step("nM, µM, mM: amounts convert among themselves, a mass never becomes an amount", molar)
        def standard_off():
            both = "[ST.files.find(f=>f.name==='B_MRM-t15.mzML'), E.files.find(f=>f.file==='B_MRM-t15.mzML')].map(f=>f.type+' '+f.time).join()"
            row("B_MRM-t15", "select[data-k=type]").select_option("blank"); wait_for_js(pg, both + "==='blank null,blank null'")
            row("B_MRM-t15", "select[data-k=type]").select_option("sample"); wait_for_js(pg, both + "==='sample 15,sample 15'")      # back to a sample: the time of the name is there again
            pg.evaluate("samplesEdit([{file:'B_MRM-t15.mzML',role:'std'}])"); wait_for_js(pg, both + "==='standard null,standard null'")      # the same from the list of the files
            pg.evaluate("samplesEdit([{file:'B_MRM-t15.mzML',role:'sample'}])"); wait_for_js(pg, both + "==='sample 15,sample 15'")
        step("the role is editable, and a sample again has the time it had", standard_off)
        pg.click("text=Load data"); ready(pg)
        open_kind(pg, "mrm"); ready(pg)
        pg.screenshot(path=SH + "152_mrm.png")
        def mrm_ui():
            assert pg.locator("#calbar").count() == 0 and pg.locator("#np-cal").count() == 0 and pg.locator("[data-o=cal]").count() == 0, "the calibration line is made in Excel: no strip, no button"
            assert pg.evaluate("E.panels.some(p=>p.type==='mrm'&&p.imode==='man'&&p.intf==='all')")
            assert pg.locator("#flst abbr.ftag[title=Standard]").count() >= 1 and pg.locator("#flst abbr.ftag").first.inner_text() == "std" and pg.locator("#flst .fgh", has_text="MRM").count() == 1, pg.inner_text("#flst")[:200]      # header = the experiment (MRM), standard / samples as small sub-groups
        step("MRM session: no calibration strip, integration tool ready", mrm_ui)
        def integrate():
            pg.evaluate("E.files.filter(f=>f.kind==='mrm').forEach(f=>f.vis=true); syncBrowse(); redrawAll()")
            i = pg.evaluate("E.panels.findIndex(p=>p.type==='mrm'&&(p.tr===CAL.quant||(Array.isArray(p.tr)&&p.tr.includes(CAL.quant))))")
            ap = pg.evaluate("""(i)=>{const p=E.panels[i],s=p._a.sr[0];let m=0;s.y.forEach((v,j)=>{if(v>s.y[m])m=j});return s.x[m]}""", i)
            def pt(x): return pg.evaluate("""([i,x])=>{const p=E.panels[i],r=p.cv.getBoundingClientRect();return {px:r.left+p._a.X(x),py:r.top+r.height/2}}""", [i, x])
            a, b = pt(ap - 0.3), pt(ap + 0.3)
            def drag(): pg.mouse.move(a["px"], a["py"]); pg.mouse.down(); pg.mouse.move(b["px"], b["py"], steps=8); pg.mouse.up()
            # one drag = the one trace under the pointer = one undo step; the same drag again replaces its window, never doubles it
            tot = "tabPanels().filter(p=>p.type==='mrm').reduce((s,p)=>s+p.ints.length,0)"
            drag(); wait_for_js(pg, tot + "===1")
            pg.keyboard.press("Control+z"); wait_for_js(pg, tot + "===0")
            pg.keyboard.press("Control+Shift+z"); wait_for_js(pg, tot + "===1")
            drag(); pg.wait_for_timeout(800); assert pg.evaluate(tot) == 1, pg.evaluate(tot)
            # each of the 5 MRM files in turn, alone on the panel: every file keeps the window drawn on it
            for k in pg.evaluate("E.files.filter(f=>f.kind==='mrm').map(f=>f.k)"):
                pg.evaluate("k=>{E.files.filter(f=>f.kind==='mrm').forEach(f=>f.vis=f.k===k); syncBrowse(); redrawAll()}", k); ready(pg)
                a, b = pt(ap - 0.3), pt(ap + 0.3); drag(); wait_for_js(pg, f"tabPanels().some(p=>p.type==='mrm'&&p.ints.some(t=>t.k==={k}))")
            pg.evaluate("E.files.filter(f=>f.kind==='mrm').forEach(f=>f.vis=true); syncBrowse(); redrawAll()"); ready(pg)
            assert pg.evaluate("tabPanels().filter(p=>p.type==='mrm').flatMap(p=>p.ints.map(t=>t.k)).sort().join()") == "1,2,3,4,5", pg.evaluate("tabPanels().filter(p=>p.type==='mrm').map(p=>p.ints.map(t=>t.k))")
            # make the areas differ (as real standards do): the window of each standard scales with its concentration
            pg.evaluate(f"""()=>{{tabPanels().filter(p=>p.type==='mrm').forEach(p=>{{p.ints.forEach(it=>{{const f=E.files[it.k],c=f.type==='standard'?f.conc:3,h=0.12*Math.min(c,10)/10+0.03,ap={ap};it.a=ap-h;it.b=ap+h}});draw(p)}})}}""")
            pg.wait_for_timeout(1200)
            wait_for_js(pg, "!!document.querySelector('#manint-h')", timeout=60000)
            pg.evaluate("(h => { if (h.getAttribute('aria-expanded') !== 'true') h.click(); })(document.querySelector('#manint-h'))"); wait_for_js(pg, "document.querySelectorAll('#manint tr').length > 5", timeout=60000)
            tb = pg.inner_text("#manint"); assert "Conc." in tb and "Area contro tempo" not in tb, tb[:300]
            rows = pg.evaluate("[...document.querySelectorAll('#manint tr')].map(r=>[...r.children].map(c=>c.textContent))")
            assert any("Std_5" in " ".join(r) and any(c.strip() not in ("", "–") and c.strip().replace(".", "").isdigit() for c in r) for r in rows), rows[:4]      # the concentration of the standards is in the table
            with pg.expect_download() as d: pg.click("#manint [data-xlsx]")
            xr = xlsx_rows(d.value.path()); head = [c[1] for c in xr[0] if c]; assert "Conc." in head and "Channel" in head and "Sample" in head, head
            assert "Type of file" in head, head      # the role of each file is appended after the engine's columns
            assert head.index("Type of file") > head.index("Origin"), head
            body = [[c[1] if c else None for c in r_] for r_ in xr[1:]]
            std = {r_[head.index("file")]: r_[head.index("Conc.")] for r_ in body if r_[head.index("Type of file")] == "standard"}
            assert std == {"Std_1ppm.mzML": "1 mg/L", "Std_5.mzML": "5 mg/L", "std_10mgL.mzML": "10 mg/L"}, std
            assert len(body) == 5 and all(">" in r_[head.index("Channel")] and r_[head.index("Area (counts × s)")] > 0 for r_ in body), body[:2]
            with pg.expect_download() as dc: pg.click("#manint [data-dl]")
            assert dc.value.suggested_filename == "manual-integrations.csv", dc.value.suggested_filename
            ln = open(dc.value.path(), encoding="utf-8").read().rstrip("\n").split("\n")
            assert ln[0].startswith("# mzLab ") and "Std_1ppm" in ln[0], ln[0]; ln = [x for x in ln if not x.startswith("#")]      # the first line says the program, the files and the settings
            assert ln[0].startswith("channel,sample,") and "area" in ln[0].split(","), ln[0][:80]      # the engine's bytes, ',' separated
            assert len(ln) > 5 and all(l.count(",") >= ln[0].count(",") for l in ln[1:]), ln[1:3]
        step("a drag integrates one trace and a new drag replaces it; every file in the table, Excel and CSV", integrate)
finally:
    r.close()
print("\nSTEPS"); [print(" ", s) for s in steps]
print([e for e in r.errs if "ERR_ABORTED" not in str(e)])
