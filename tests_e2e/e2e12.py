# e2e12: experiment type column, sidebar, no Export/Integrations buttons, integration icons, MS2 chromatogram, PNG without cursor, Method layout, italic m/z
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
def flst_own(pg):
    """text of the file list (headings and rows of every experiment type)"""
    return pg.evaluate("[...document.querySelectorAll('#flst .fgh, #flst .fl')].map(e=>e.innerText).join('\\n')")
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e12.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
def shown(pg, panel, id):
    """the tool button is offered in the bar (an unavailable one is hidden there, never greyed)"""
    return bar_loc(pg, panel, id).is_visible()
r = Run(port=8822, wd="/tmp/wd12")
F = FILES + ["B_FullMass-t10"]      # a sixth file of the B series (the old extra file was not in the data repository)
with sync_playwright() as p:
    pg = r.page(p)
    pg.set_input_files("#pick", [mz(f) for f in F]); pg.wait_for_timeout(2500)
    pg.screenshot(path=SH + "120_start.png")
    def column():
        rows = pg.evaluate("ST.files.map(f=>[f.name,f.kind])")
        d = {n: (k,) for n, k in rows}
        assert d["B_MRM-t0.mzML"][0] == "mrm" and d["B_MS2-t15.mzML"][0] == "ms2" and d["B_FullMass-t0.mzML"] == ("full",), d
        assert "Experiment" in pg.inner_text("#flist") and "MS2 (Product Ion)" in pg.inner_text("#flist") and "MRM" in pg.inner_text("#flist") and "Full Scan" in pg.inner_text("#flist") and "EMS" not in pg.inner_text("#flist")
    step("start screen detects the experiment from the content", column)
    pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg)      # the list is opened file by file: the view starts on the first file of the list, whatever its experiment
    pg.evaluate("E.files.forEach(f=>f.vis=true); syncBrowse(); redrawAll()")
    pg.screenshot(path=SH + "121_data.png")
    def side():
        t = flst_own(pg); assert "scan MS1" not in t and "RT 0.5" not in t and "Double-click" not in pg.inner_text("#dfiles"), t
        assert "FULL SCAN" in t.upper() and "EMS" not in t, t
        hd = pg.evaluate("[...document.querySelectorAll('#flst .fgh span:not(.chv)')].map(e=>e.innerText)"); assert [h.lower() for h in hd] == ["full scan", "ms2 (product ion)", "mrm"], hd
        assert pg.locator("#dtabs, #ovbtn, #tabempty").count() == 0, "the three tabs and the overview button are gone"
        assert pg.locator("#flst .fgh").count() >= 1 and pg.locator("#flst .tag").count() == 0 and pg.locator('#flst .hq').count() == 0
        assert pg.locator("#np-export, #np-ints, #kindinfo").count() == 0
        assert pg.locator("#credits").count() == 0 and pg.locator('.pnl.chrom [data-o=norm]').count() == 0
        fw = pg.evaluate("document.querySelector('.pnl.chrom [data-o=mz0]').offsetWidth"); assert fw < 90, fw
    step("sidebar slim, no EMS, no Export/Integrations/Detected", side)
    def integ():
        c = pg.locator('.pnl.chrom').first
        bar(pg, ".pnl.chrom", "iauto"); box = c.locator("canvas").bounding_box()
        x = pg.evaluate("E.panels[0]._a.X(14.33)"); pg.mouse.click(box["x"] + x, box["y"] + 120); pg.wait_for_timeout(500)
        assert pg.is_visible("#askdlg") and "not the TIC" in pg.inner_text("#asktxt") and pg.evaluate("E.panels[0].ints.length") == 0
        pg.click("#askno"); bar(pg, ".pnl.chrom", "iauto")
        # zoom tool on the chromatogram
        bar(pg, ".pnl.chrom", "izoom")
        pg.mouse.move(box["x"] + pg.evaluate("E.panels[0]._a.X(13)"), box["y"] + 100); pg.mouse.down(); pg.mouse.move(box["x"] + pg.evaluate("E.panels[0]._a.X(16)"), box["y"] + 100, steps=5); pg.mouse.up(); pg.wait_for_timeout(500)
        z = pg.evaluate("E.panels[0].zoom"); assert z and abs(z[0] - 13) < 0.1 and abs(z[1] - 16) < 0.1, z
        assert bar_loc(pg, ".pnl.chrom", "fit").is_enabled(); bar(pg, ".pnl.chrom", "fit"); bar(pg, ".pnl.chrom", "izoom"); assert bar_loc(pg, ".pnl.chrom", "fit").is_disabled()
        # XIC panel with a chosen window, then auto + manual integration on a chosen file
        open_xic(pg); pg.fill("#xic-mz", "364"); pg.click("#xic-go"); ready(pg)
        xi = pg.evaluate("E.panels.findIndex(p=>p.type==='xic')"); xp = pg.locator('.pnl.xic').first
        assert pg.evaluate(f"E.panels[{xi}].traces[0].w") == 0.5
        bar(pg, ".pnl.xic", "iauto"); assert shown(pg, ".pnl.xic", "intf")
        xbox = xp.locator("canvas").bounding_box(); xx = pg.evaluate(f"E.panels[{xi}]._a.X(14.33)")
        bar_pick(pg, ".pnl.xic", "intf", value="all"); pg.mouse.click(xbox["x"] + xx, xbox["y"] + 120); pg.wait_for_timeout(600)
        n = pg.evaluate(f"[E.panels[{xi}].ints.length, E.panels[{xi}]._a.sr.length]"); assert n[0] == n[1] and n[0] > 1, n
        pg.screenshot(path=SH + "122_integr.png")
        pg.evaluate(f"E.panels[{xi}].ints=[]"); bar_pick(pg, ".pnl.xic", "intf", index=2)
        pg.mouse.click(xbox["x"] + xx, xbox["y"] + 120); pg.wait_for_timeout(600)
        assert pg.evaluate(f"E.panels[{xi}].ints.length") == 1
        bar(pg, ".pnl.xic", "iauto"); bar(pg, ".pnl.xic", "iman")
        pg.mouse.move(xbox["x"] + pg.evaluate(f"E.panels[{xi}]._a.X(5)"), xbox["y"] + 100); pg.mouse.down(); pg.mouse.move(xbox["x"] + pg.evaluate(f"E.panels[{xi}]._a.X(6)"), xbox["y"] + 100, steps=5); pg.mouse.up(); pg.wait_for_timeout(500)
        assert pg.evaluate(f"E.panels[{xi}].ints.length") == 2 and pg.locator(".pnl.xic [data-a=itab], #pbar [data-a=itab]").count() == 0
        bar(pg, ".pnl.xic", "iman")
        # header: only the m/z range; quick file chooser; RT readout bottom right; clear integrations
        xp.locator('[data-a=cpar]').click()      # the m/z edges live in «Range»
        assert xp.locator('[data-o=xlo]').input_value() == "363.8" and xp.locator('[data-o=xhi]').input_value() == "364.8" and xp.locator('#xic-q, [data-o=tol]').count() == 0
        ready(pg)      # a redraw of the header still in flight would replace the typed fields (seen on a slow runner)
        xp.locator('[data-o=xlo]').fill("363,9"); xp.locator('[data-o=xlo]').press("Enter")      # the upper edge keeps 364.8: filling it again fires no change, so the pair would wait for a blur
        wait_for_js(pg, f"Math.abs(E.panels[{xi}].traces[0].w - 0.45) < 0.011", 15000)
        tw = pg.evaluate(f"[E.panels[{xi}].traces[0].mz, E.panels[{xi}].traces[0].w]"); assert abs(tw[0] - 364.35) < 0.011 and abs(tw[1] - 0.45) < 0.011, tw
        nv = pg.evaluate("tabFiles().filter(f=>f.vis).length")
        xp.locator('.fcount').click(); pg.wait_for_timeout(200); assert pg.locator("#fpop input").count() == pg.evaluate("tabFiles().length")
        pg.locator("#fpop input").first.uncheck(); pg.wait_for_timeout(1200); assert pg.evaluate("tabFiles().filter(f=>f.vis).length") == nv - 1
        pg.locator("#fpop .fn").nth(2).click(); pg.wait_for_timeout(1200); assert pg.evaluate("tabFiles().filter(f=>f.vis).length") == 1
        pg.locator("#fpop [data-all='1']").click(); pg.wait_for_timeout(800); pg.mouse.click(5, 5)
        assert not xp.locator(".rd").is_visible(), "the line under the graph is gone (the info is in the mouse box)"
        bar(pg, ".pnl.xic", "iall"); pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('panel.iclr')")).first.click()
        wait_for_js(pg, "E.panels.find(p=>p.type==='xic').ints.length === 0", 5000); bar(pg, ".pnl.xic", "iall")
        assert not pg.locator("#ctx >> text=" + pg.evaluate("I18N.t('panel.iclr')")).count(), "nothing to clear: the entry is not in the menu"; pg.keyboard.press("Escape")
    step("zoom tool, TIC refuses, XIC window from-to, integration of a chosen file", integ)
    def ms2():
        open_kind(pg, "ms2"); ready(pg)
        assert pg.locator("#expbar").count() == 0
        ch = pg.evaluate("tabPanels('ms2').filter(p=>p.type==='chrom').map(p=>[p.prec,p._a.sr[0].x.length])")
        assert len(ch) == 1 and ch[0][1] > 0, ch      # one pair of graphs (since 7/10); the precursor is chosen in the list
        assert flst_own(pg).upper().count("MS2 (PRODUCT ION)") == 1
        pg.evaluate("(()=>{const p=E.panels.find(p=>p.tab==='ms2'&&p.type==='chrom');p._parOpen=true;ctl(p)})()")      # the precursor lives in the Parameters popover
        sel = pg.locator('.pnl.chrom [data-o=prec]:visible').first; assert sel.count() == 1
        pg.screenshot(path=SH + "123_ms2.png")
    step("MS2 chromatogram: choose the precursor", ms2)
    def png():
        open_kind(pg, "full"); pg.evaluate("E.files.forEach(f=>f.vis=true);syncBrowse();redrawAll()"); pg.wait_for_timeout(1200)
        assert pg.evaluate("E.panels[0].cur") is not None
        with pg.expect_download() as d: dlmenu(pg, '.pnl.chrom', 'png')
        pg.wait_for_timeout(500); print("PNG", d.value.suggested_filename); d.value.save_as("/tmp/chrom.png")
        with pg.expect_download() as d2: dlmenu(pg, '.pnl.spec', 'png')
        d2.value.save_as("/tmp/spec.png")
        assert pg.evaluate("E.panels[0]._exp") in (False, None)
    step("PNG downloads", png)
    def method():
        pg.evaluate("activeFile(E.files.findIndex(f=>f.kind==='mrm'));renderFileList();renderNav()")
        pg.set_input_files("input[type=file][accept*='.dam']", []) if False else None
        pg.click("#np-method"); ready(pg); t = pg.inner_text("#bigdlg"); assert "Q1 (m/z)" in t and "Q3 (m/z)" in t and "Dwell" in t, t[:300]
        pg.screenshot(path=SH + "124_method_mrm.png"); pg.click("#bigx")
        pg.evaluate("activeFile(E.files.findIndex(f=>f.kind==='ms2'));renderFileList();renderNav()"); pg.click("#np-method"); ready(pg); wait_for_js(pg, "document.querySelector('#bigdlg').innerText.includes('Precursors (Q1)')")
        assert "Precursors (Q1)" in pg.inner_text("#bigdlg") and "Collision energy" in pg.inner_text("#bigdlg"); pg.screenshot(path=SH + "125_method_ms2.png"); pg.click("#bigx")
    step("Method: MRM transitions and MS2 precursors listed", method)
    def ital():
        n = pg.evaluate("[...document.querySelectorAll('#v-data *')].filter(e=>e.children.length==0&&e.tagName!=='I'&&e.tagName!=='OPTION'&&e.tagName!=='SCRIPT'&&/m\\/z/.test(e.textContent)).map(e=>e.outerHTML.slice(0,100))")
        assert not n, n
    step("m/z always italic in the page", ital)
    pg.wait_for_timeout(500)
    r.errs = [e for e in r.errs if "openchemlib" not in str(e) and "404" not in str(e)]
    r.close()
for s in steps: print(" ", s)
print(r.errs[:6])
