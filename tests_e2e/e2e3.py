import sys, re; import os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
def pt(pg, idx, x=None, y=None):
    """page coords of canvas point in panel idx at data x (and fractional y 0..1 of plot height)."""
    return pg.evaluate("""([i,x,fy])=>{const p=E.panels[i],r=p.cv.getBoundingClientRect(),a=p._a;
        return {px:r.left+(x==null?(M.l+(a.W-M.r))/2:a.X(x)), py:r.top+(fy==null?r.height/2:(r.height-60)*fy+10)}}""", [idx, x, y])
def click_menu(pg, text):
    pg.locator("#ctx div", has_text=text).first.click()
steps = []
# a failure keeps Playwright's call log and a screenshot in .verifica/ (the CI artifact): a click that times out says what held it (disabled, covered, moving)
FAILSHOT = ROOT / ".verifica" / "shots"
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        steps.append((name, "FAIL " + str(e).split("\n")[0][:200]))
        print("FAIL DETAIL", name, "\n" + str(e)[:4000])
        try:
            FAILSHOT.mkdir(parents=True, exist_ok=True); pg.screenshot(path=str(FAILSHOT / ("e2e3_" + re.sub(r"\W+", "_", name) + ".png")))
            print("state", pg.evaluate("({cur: E.cur, browse: E.browse, tab: E.tab, fnext: (b => b && {dis: b.disabled, inert: !!b.closest('[inert]'), top: (r => { const t = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return t && t.tagName + (t.id ? '#' + t.id : '') + (t.getAttribute('class') ? '.' + t.getAttribute('class') : '') })(b.getBoundingClientRect())})(document.querySelector('#fnext')), dlg: [...document.querySelectorAll('dialog[open]')].map(d => d.id)})"))
        except Exception as e2: print("no screenshot:", str(e2).split("\n")[0])
r = Run()
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [mz(f) for f in FILES])
        pg.wait_for_selector("text=Load data")
        pg.click("text=Load data"); ready(pg)
        pg.screenshot(path=SH + "10_opened.png")
        # find the TIC apex of the first full-scan file
        info = pg.evaluate("""()=>{const p=E.panels[0];const s=p._a.sr[0];let m=0;s.ys.forEach((v,i)=>{if(v>s.ys[m])m=i});return {rt:s.x[m],n:p._a.sr.length}}""")
        print("TIC apex", info)
        rt = info["rt"]
        def drag_spec():
            a = pt(pg, 0, rt - 0.15); b = pt(pg, 0, rt + 0.15)
            pg.mouse.move(a["px"], a["py"]); pg.mouse.down(); pg.mouse.move(b["px"], b["py"], steps=8); pg.mouse.up(); wait_for_js(pg, "!!E.panels[1] && E.panels[1].r0 != null")
            assert pg.evaluate("E.panels[1].r0") is not None
        step("drag chromatogram -> spectrum", drag_spec)
        pg.screenshot(path=SH + "11_spectrum.png")
        # right click on tallest spectrum peak
        def xic_from_spec():
            top = pg.evaluate("""()=>{const p=E.panels[1],d=p._a.data[0].d;let m=0;d.y.forEach((v,i)=>{if(v>d.y[m])m=i});return {mz:d.mz[m]}}""")
            print("spec top m/z", top)
            c = pt(pg, 1, top["mz"])
            pg.mouse.click(c["px"], c["py"], button="right"); wait_for_js(pg, "document.querySelectorAll('#ctx div').length>0")
            click_menu(pg, "Extract XIC"); wait_for_js(pg, "E.panels.some(p=>p.type==='xic' && p._a)")      # the XIC appears at once, no window
            assert pg.evaluate("E.panels.some(p=>p.type==='xic')")
        step("spectrum right-click -> XIC panel", xic_from_spec)
        pg.screenshot(path=SH + "12_xic.png")
        def add_ion():
            xi = pg.evaluate("E.panels.findIndex(p=>p.type==='xic')")
            pg.evaluate("openXic(E.panels.find(p=>p.type==='xic'))"); pg.fill("#xic-mz", "200"); pg.click("#xic-go"); ready(pg)
            assert pg.evaluate(f"E.panels[{xi}].traces.length") == 2
        step("add second ion", add_ion)
        def split_merge():
            pg.locator('.pnl.xic [data-o="split"]').first.click(); wait_for_js(pg, "E.panels.filter(p=>p.type==='xic').length===2")
            n = pg.evaluate("E.panels.filter(p=>p.type==='xic').length"); assert n == 2, n
            wait_still(pg, ".pnl.xic")      # the page brings the two panels into view a moment later: a slow runner measured the place before it
        step("split XIC", split_merge)
        def integrate():
            xi = pg.evaluate("E.panels.findIndex(p=>p.type==='xic')")
            rt2 = pg.evaluate(f"""()=>{{const s=E.panels[{xi}]._a.sr[0];let m=0;s.ys.forEach((v,i)=>{{if(v>s.ys[m])m=i}});return s.x[m]}}""")
            c = pt(pg, xi, rt2)
            pg.mouse.click(c["px"], c["py"], button="right"); wait_for_js(pg, "document.querySelectorAll('#ctx div').length>0")
            click_menu(pg, "Integrate peak"); wait_for_js(pg, f"E.panels[{xi}].ints.length>=1")
            n = pg.evaluate(f"E.panels[{xi}].ints.length"); assert n >= 1, n
            # The first results row scrolls the page on the next frame.
            # Measure both ends of the drag after that layout change.
            pg.locator("#manint-x tbody tr").first.wait_for(state="visible")
            frames(pg, 2)
            it = pg.evaluate(f"E.panels[{xi}].ints[0]")
            a = pt(pg, xi, it["a"]); b = pt(pg, xi, it["a"] - 0.1)
            pg.mouse.move(a["px"], a["py"]); pg.mouse.down(); pg.mouse.move(b["px"], b["py"], steps=6); pg.mouse.up()
            it2 = pg.evaluate(f"E.panels[{xi}].ints[0]"); assert it2["a"] < it["a"] - 0.01, (it, it2)
        step("integrate + drag bar", integrate)
        pg.screenshot(path=SH + "13_integrated.png")
        def ints_tbl():
            pg.wait_for_selector("#manint-x tbody tr", timeout=30000)
            assert pg.locator("#manint-x").count() == 1 and pg.locator('.pnl.xic [data-a="itab"]').count() == 0
            pg.screenshot(path=SH + "14_ints.png")
        step("integration table on the card", ints_tbl)
        def method():
            pg.click("#np-method"); ready(pg)
            txt = pg.inner_text("#bigdlg"); assert "Method" in txt or len(txt) > 50
            pg.screenshot(path=SH + "15_method_full.png"); pg.click("#bigx")
            pg.evaluate("E.cur=1;E.browse=true;renderFileList();renderNav()")   # MRM file
            pg.click("#np-method"); ready(pg)
            pg.screenshot(path=SH + "16_method_mrm.png"); pg.click("#bigx")
            pg.evaluate("E.browse=false;E.cur=0;renderFileList();renderNav();redrawAll()")
        step("method popup (full + mrm)", method)
        def nav():
            pg.evaluate("E.browse=true;renderNav();redrawAll()"); wait_for_js(pg, "!document.querySelector('#fnext').disabled")      # the file arrows work with "Selected file only" (with "All overlaid" they are disabled)
            pg.click("#fnext"); ready(pg); pg.click("#fnext"); ready(pg)
            pg.keyboard.press("ArrowLeft"); ready(pg); frames(pg, 2)
            assert pg.evaluate("E.panels.some(p=>p.type==='xic'&&p.traces.length>=1)")
        step("file arrows keep XIC", nav)
        pg.screenshot(path=SH + "18_nav.png")
        pg.evaluate("uiSave(true)"); wait_for_js(pg, "!!NB.session && !!NB.ui")   # autosave
        # reload page: session restore
        pg.reload(); wait_for_js(pg, "typeof E !== 'undefined' && E.files.length >= 1", 60000)
        pg.screenshot(path=SH + "20_restored.png")
        print("after reload", pg.evaluate("({f:E.files.length,p:E.panels.map(p=>p.type+':'+(p.traces||[]).length+':'+p.ints.length)})"))
        wait_for_js(pg, "!!document.querySelector('#nav button[data-v=flow]')", 60000)
        step("tabs Data, Drawing and Flow at first load", lambda: (lambda n: None if sorted(n) == sorted(["data", "draw", "flow"]) else (_ for _ in ()).throw(AssertionError(n)))(pg.evaluate("[...document.querySelectorAll('#nav button[data-v]')].map(b=>b.dataset.v)")))
        pg.click("text=Drawing"); wait_for_js(pg, "!document.querySelector('#v-draw').hidden"); pg.screenshot(path=SH + "22_draw.png")
        b = None
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
