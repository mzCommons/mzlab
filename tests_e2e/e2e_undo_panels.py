"""Undo and redo when panels close and open again (history.js idNow, pannelli.js placesNow): a panel that comes back has a new id, and every older step must still find it.
No second copy of a panel, the same rows as before, the live spectrum linked again, and a redo that is not emptied by a panel that closes on its own."""
# covers: mzlab/web/pannelli.js, mzlab/web/panels-undo.js, mzlab/web/history.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, hr_variants
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8931, wd="/tmp/wd_undo_panels")
SHAPE = "[...E.panels].sort((a,b)=>a.y-b.y||a.x-b.x).map(q=>[q.type,Math.round(q.y),Math.round(q.el.getBoundingClientRect().width)].join())"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        def load(*names):
            pg.set_input_files("#pick", [str(EX / n) for n in names]); pg.click("#opbtn"); ready(pg)
            wait_for_js(pg, "E.panels.some(q=>q.type==='spec'&&q._a)"); ready(pg); pg.evaluate("HISTORY.clear()")
        def undo(): pg.evaluate("HISTORY.undo()"); ready(pg)
        def redo(): pg.evaluate("HISTORY.redo()"); ready(pg)
        def same(want, what):
            got = pg.evaluate(SHAPE); assert got == want, f"{what}: {want} -> {got}"
        load("FullScan-0min.mzML", "FullScan-30min.mzML")
        base = pg.evaluate(SHAPE)
        LIVE = "E.panels.filter(q=>q.type==='spec'&&q.link===E.panels.find(c=>c.type==='chrom').id).length"
        def opened():
            title = pg.evaluate("E.panels.find(q=>q.type==='spec').title")
            pg.evaluate("newSpec(E.panels.find(q=>q.type==='chrom'),5,5.1,E.panels.find(q=>q.type==='spec').k)"); ready(pg)
            two = pg.evaluate(SHAPE); assert len(two) == 3 and pg.evaluate(LIVE) == 1, two
            undo(); same(base, "undo"); assert pg.evaluate(LIVE) == 1, "the old spectrum follows the chromatogram again"
            assert pg.evaluate("E.panels.find(q=>q.type==='spec').title") == title
            redo(); same(two, "redo"); assert pg.evaluate(LIVE) == 1, "only the new spectrum is live"
        step("a new spectrum: undo links the old one again, redo gives back the same rows", opened)
        def closed():
            if pg.evaluate("E.panels.length") < 3: pg.evaluate("newSpec(E.panels.find(q=>q.type==='chrom'),5,5.1,E.panels.find(q=>q.type==='spec').k)"); ready(pg)
            before = pg.evaluate(SHAPE)
            pg.evaluate("closePanelWithUndo([...E.panels].sort((a,b)=>a.y-b.y)[1])"); ready(pg); one = pg.evaluate(SHAPE)
            undo(); same(before, "undo of a close"); redo(); same(one, "redo of a close"); undo(); same(before, "second undo")
            pg.evaluate("closeAllPanels()"); ready(pg); assert pg.evaluate("E.panels.length") == 0
            undo(); same(before, "undo of close all")
            undo(); undo(); same(base, "the older steps find the panels opened again")
        step("the X of a panel and of all the panels: undo gives back the same rows", closed)
        def source():
            assert pg.evaluate(LIVE) == 1; before = pg.evaluate(SHAPE)
            for lap in range(2):
                pg.evaluate("closePanelWithUndo(E.panels.find(q=>q.type==='chrom'))"); ready(pg); undo(); same(before, "undo of the close")
                assert pg.evaluate(LIVE) == 1, f"lap {lap}: the spectrum follows the chromatogram that came back"
        step("the X of a chromatogram: undo links its spectrum again", source)
        def files():
            pg.evaluate("HISTORY.clear()"); before = pg.evaluate(SHAPE)
            pg.evaluate("fileViewDo(()=>{E.files[0].label='first'})"); ready(pg)
            pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='chrom');pushZh(p);p.zoom=[2,6];draw(p)})()"); ready(pg)
            pg.evaluate("fileViewDo(()=>{E.files.forEach(f=>{f.vis=false})});renderFileList();redrawAll()"); ready(pg)
            assert pg.evaluate("E.panels.length") == 0, "no file shown, no panel"
            undo(); same(before, "undo of the ticks"); undo(); assert pg.evaluate("E.panels.find(q=>q.type==='chrom').zoom") is None, "the zoom step finds the chromatogram opened again"
            undo(); same(before, "undo of the name: no second copy of a panel"); assert pg.evaluate("E.files[0].label") != "first"
            redo(); same(before, "redo of the name"); redo(); redo(); assert pg.evaluate("E.panels.length") == 0
            undo(); same(before, "undo of the ticks again")
        step("file names and ticks: no second copy of a panel", files)
        def wheel():
            pg.evaluate("HISTORY.clear()"); b = pg.evaluate("(()=>{const r=E.panels.find(q=>q.type==='chrom').cv.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()")
            pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='chrom');p.zoom=null;draw(p)})()"); ready(pg)
            pg.evaluate("""([x,y])=>{const c=E.panels.find(q=>q.type==='chrom').cv, w=()=>c.dispatchEvent(new WheelEvent('wheel',{bubbles:true,cancelable:true,clientX:x,clientY:y,deltaY:-120,ctrlKey:true}));
              w(); HISTORY.undo(); w();}""", b); ready(pg)
            assert pg.evaluate("[HISTORY.stack.v.length, HISTORY.stack.r.length]") == [1, 0], "a wheel step right after an undo is a step of its own"
        step("the wheel right after an undo", wheel)
        def pair():
            """The Full Scan of an MS2 pair closes its product spectrum too, as a second step: the redo must not record it again."""
            wait_for_js(pg, "E.panels.some(q=>q.duo!=null)"); pg.evaluate("HISTORY.clear()"); n = pg.evaluate("E.panels.length")
            pg.evaluate("closePanelWithUndo(E.panels.find(q=>q.duo!=null))"); ready(pg); wait_for_js(pg, "HISTORY.stack.v.length===2"); ready(pg)
            undo(); undo(); assert pg.evaluate("E.panels.length") == n
            assert pg.evaluate("(()=>{const a=E.panels.find(q=>q.duo!=null);return !!a&&E.panels.find(q=>q.id===a.duo)?.dda===a.id})()"), "the two spectra are a pair again"
            redo(); hold(pg, 200); assert pg.evaluate("HISTORY.stack.r.length") == 1, "the redo of the second close is still there"
            redo(); assert pg.evaluate("E.panels.length") == n - 2
        r.b.close(); pg = r.page(p); load("HRMS-0min.mzML", "HRMS-10min.mzML")
        step("a pair of spectra: the redo keeps its next step", pair)
        def later_file():
            folder = synth("undo_panels")
            full = hr_variants(folder / "HR_DDA-Exploris-t30.mzML", folder)[0]
            other = folder / "second.mzML"
            other.write_bytes(full.read_bytes())
            load(full, other)
            ticks = pg.locator("#flst .fl input[data-k]")
            ticks.first.check(); ticks.last.uncheck(); ready(pg)
            assert ticks.count() == 2 and ticks.first.is_checked()
            pg.evaluate("openWithUndo(addPanel('chrom', {tab:E.tab}))"); ready(pg)
            count = pg.locator(".pnl.chrom").count()
            assert count >= 2
            pg.locator(".pnl.chrom .hd .x").last.click(); ready(pg)
            pg.locator("#flst .fl .nm").last.click(); ready(pg)
            def state():
                return [pg.locator(".pnl.chrom").count(), pg.evaluate("visNow().length"), pg.locator("#flst .fl input[data-k]:checked").count()]
            assert state() == [count - 1, 2, 2], state()
            undo(); restored = state()
            redo(); closed = state()
            assert restored == [count, 2, 2] and closed == [count - 1, 2, 2], (restored, closed)
        r.b.close(); pg = r.page(p)
        step("undo and redo keep the file opened by name after a panel closed", later_file)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
