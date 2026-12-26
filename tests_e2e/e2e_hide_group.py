"""Hiding a group of files and showing it again gives back its panels with their integrations, zoom and links (hidden-panels.js, #6963); so do undo, redo and a reload while the group is hidden.
A file that is removed, not hidden, still closes its panels; what they hold of a file that stays in the list waits for it."""
# covers: mzlab/web/hidden-panels.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_hide_group.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:400]))
r = Run(port=8967, wd="/tmp/wd_hide_group")
# what the user made, panel by panel from the top: type, tab, place, zoom, traces, integrations, the panel it follows
SHAPE = """(() => { const l = [...E.panels].sort(LAYOUT.ordine), at = id => l.findIndex(q => q.id === id);
  return l.map(q => [q.type, q.tab, Math.round(q.y), Math.round(q.h), (q.zoom || []).join(), (q.traces || []).map(t => t.mz).join(), (q.ints || []).map(i => [i.a, i.b].join('-')).join(), at(q.link)].join('|')); })()"""
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        def box(kind, on):
            for g in pg.evaluate("t => [...new Set(E.files.filter(f => f.kind === t && !f.gone).map(f => grpOf(f)))]", kind):
                pg.locator(f"#flst .gall[data-g='{g}']").first.set_checked(on); ready(pg)
        def tabs(): return pg.evaluate("[...new Set(E.panels.map(q => q.tab))].sort()")
        def same(want, what):
            got = pg.evaluate(SHAPE); assert got == want, f"{what}: {want} -> {got}"
        pg.set_input_files("#pick", [str(EX / n) for n in ("FullScan-0min.mzML", "FullScan-30min.mzML", "MRM-Std-2.4ppm.mzML", "MRM-Std-18ppm.mzML")]); pg.click("#opbtn"); ready(pg); wait_for_js(pg, "E.files.length === 4 && E.panels.some(q => q.el)")
        for kind in ("full", "mrm"): box(kind, True)      # only the first type is ticked at the start
        wait_for_js(pg, "['full','mrm'].every(t => E.panels.some(q => q.tab === t && q.el)) && E.panels.some(q => q.type === 'spec' && q._a)"); ready(pg)
        def make():
            pg.evaluate("intAll(E.panels.find(q => q.tab === 'mrm' && q.type !== 'spec'))")
            wait_for_js(pg, "E.panels.find(q => q.tab === 'mrm' && q.type !== 'spec').ints.length > 0"); ready(pg)
            pg.evaluate("""(() => { const c = E.panels.find(q => q.tab === 'full' && q.type === 'chrom'); c.zoom = [2, 6]; draw(c);
              c.ints.push({ ...E.panels.find(q => q.tab === 'mrm' && q.ints.length).ints[0], a: 3, b: 4, k: 0, file: E.files[0].file, key: 'c|0|' });
              addPanel('xic', { tab: 'full', traces: [{ id: E.seq++, mz: 300.1, w: .5, label: 'a' }] }); addPanel('spec', { tab: 'full', k: 1, r0: 3, r1: 3.2, level: 1, link: null }); relayout(); fitHost(); redrawAll(); })()""")
            wait_for_js(pg, "E.panels.some(q => q.type === 'xic' && q.el)"); ready(pg)
        make(); want = pg.evaluate(SHAPE)
        def hide_show():
            for kind in ("mrm", "full"):
                box(kind, False); assert kind not in tabs(), "the hidden group has no panel"
                box(kind, True); same(want, kind)
        step("hide a group and show it: panels, integrations, zoom, place and links as before", hide_show)
        def undo_redo():
            pg.evaluate("HISTORY.clear()"); box("mrm", False); hid = pg.evaluate(SHAPE); box("mrm", True)
            for go, exp in (("undo", hid), ("undo", want), ("redo", hid), ("redo", want), ("undo", hid)):
                pg.evaluate(f"HISTORY.{go}()"); ready(pg); same(exp, go)
            box("mrm", True); same(want, "shown after an undo")
        step("undo and redo of the ticks, and a show after them: one copy of each panel", undo_redo)
        def solo():
            k = pg.evaluate("E.files.find(f => f.kind === 'full').k"); pg.evaluate("k => soloFile(E.files[k])", k); ready(pg); assert tabs() == ["full"]
            box("mrm", True); box("full", True)
            ints = pg.evaluate("E.panels.filter(q => q.tab === 'mrm').map(q => q.ints.length)"); assert sum(ints) > 0 and len(ints) == sum("|mrm|" in s for s in want), ints
        step("«only this file», then the group shown again", solo)
        def closed():
            box("full", False); pg.evaluate("HISTORY.undo()"); ready(pg); assert "xic" in pg.evaluate("E.panels.map(q => q.type)"), "the undo opens the group again"
            pg.evaluate("closePanelWithUndo(E.panels.find(q => q.type === 'xic'))"); ready(pg)
            pg.evaluate("setVisOf([E.files.find(f => f.kind === 'full' && f.vis)], false)"); ready(pg); assert "full" in tabs(), "a file of the group is still shown"
            assert "xic" not in pg.evaluate("E.panels.map(q => q.type)"), "the closed panel came back with a change of the ticks"
            pg.evaluate("HISTORY.undo()"); pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate("E.panels.filter(q => q.type === 'xic').length") == 1, "undo of the close"
        step("a panel opened again by an undo and then closed stays closed", closed)
        def reload():
            pg.evaluate("E.panels.sort(LAYOUT.ordine)"); before = [s.split("|")[4:] for s in pg.evaluate(SHAPE) if "|mrm|" in s]
            box("mrm", False); pg.evaluate("uiSave(true)"); ready(pg); pg.reload(); ready(pg)
            wait_for_js(pg, "E.panels.some(q => q.tab === 'full' && q.el)"); ready(pg)
            assert tabs() == ["full"], tabs(); box("mrm", True)
            after = [s.split("|")[4:] for s in pg.evaluate(SHAPE) if "|mrm|" in s]
            assert [s[:3] for s in after] == [s[:3] for s in before], f"{before} -> {after}"
        step("a reload while the group is hidden keeps its work", reload)
        def removed():
            pg.evaluate("E.files.filter(f => f.kind === 'mrm').forEach(f => removeFile(f))"); ready(pg)
            assert tabs() == ["full"], "a removed file closes its panels"; assert pg.evaluate("HIDDEN.save()") is None, "nothing waits for a removed file"
        step("a removed file still closes its panels", removed)
        # an area on each Full Scan, then only the second file is shown and the second file is removed
        AREAS = "E.panels.filter(q => q.tab === 'full').flatMap(q => (q.ints || []).map(i => E.files[i.k].file.slice(0, 14))).sort()"
        CHROMS = "E.panels.filter(q => q.tab === 'full' && q.type === 'chrom').length"
        def other():
            pg.evaluate("(() => { E.panels.slice().forEach(q => closePanel(q)); fileTicks(() => E.files.forEach(f => { f.vis = f.kind === 'full' && !f.gone; })); ensureLayout(); renderFileList(); redrawAll(); })()"); ready(pg)
            wait_for_js(pg, "E.panels.find(q => q.type === 'chrom')?._a?.sr.length === 2"); assert pg.evaluate(CHROMS) == 1
            pg.evaluate("(() => { const c = E.panels.find(q => q.type === 'chrom'); c._a.sr.forEach(s => addInt(c, s, 3, 4, true, true)); uiSave(); })()"); ready(pg)
            want = pg.evaluate(AREAS); assert want == ["FullScan-0min.", "FullScan-30min"], want
            solo = "n => soloFile(E.files.find(f => f.file.startsWith(n)))"
            def out():
                pg.evaluate(solo, "FullScan-30min"); ready(pg); pg.evaluate("removeRow(E.files.find(f => f.file.startsWith('FullScan-30min')))"); ready(pg)
                assert pg.evaluate("E.panels.length") == 0, "no file is shown"
            out(); pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(AREAS) == want and pg.evaluate(CHROMS) == 1, "undo of the removal"
            out(); pg.evaluate(solo, "FullScan-0min"); ready(pg); assert "FullScan-0min." in pg.evaluate(AREAS), "the area of the file that stays"
            pg.evaluate("HISTORY.undo()"); ready(pg); pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(AREAS) == want and pg.evaluate(CHROMS) == 1, ("undo after the other file was shown", pg.evaluate(AREAS), pg.evaluate(CHROMS))
            out(); wait_for_js(pg, "!E.files.some(f => f.file.startsWith('FullScan-30min'))", timeout=20000); ready(pg)
            wait_for_js(pg, "NB.ui.hidden.flatMap(h => h.ints || []).length === 1 && JSON.stringify(NB) === nbLast")      # saved without the area of the removed file
            pg.set_input_files("#pick", str(EX / "FullScan-30min.mzML")); wait_for_js(pg, "E.files.some(f => f.file.startsWith('FullScan-30min'))"); ready(pg)
            pg.evaluate("setVisOf(E.files.filter(f => f.kind === 'full'), true)"); ready(pg)
            assert pg.evaluate(AREAS) == ["FullScan-0min."], ("removed for good: its area goes, the other stays", pg.evaluate(AREAS))
        step("the areas of a hidden file stay when the last shown file is removed", other)
        # the only shown file unticked, or removed too, then the other one opened by its box or its row
        def spectrum():
            K = "n => E.files.find(f => f.file.startsWith(n) && !f.gone).k"; A, B = "FullScan-0min", "FullScan-30min"
            def click(name, what): pg.locator(f"#flst .fl:not(.pr)[data-k='{pg.evaluate(K, name)}'] {what}").first.click(); ready(pg)
            def pair(name, what):
                got = pg.evaluate("E.panels.filter(q => q.tab === 'full').sort(LAYOUT.ordine).map(q => q.type === 'spec' ? 'spec ' + E.files[q.k].file.split('.')[0] : q.type)")
                assert got == ["chrom", "spec " + name], f"{what}: {got}"
            pg.evaluate("(() => { E.panels.slice().forEach(q => closePanel(q)); HIDDEN.clear(); setVisOf(E.files, false); })()"); ready(pg); click(A, ".nm"); pair(A, "the first file alone")
            click(A, "input"); assert pg.evaluate("E.panels.length") == 0; click(B, "input"); pair(B, "the box of the other file")
            click(B, "input"); click(A, ".nm"); pair(A, "the row of the first file")
            click(A, "input"); pg.evaluate("n => removeRow(E.files.find(f => f.file.startsWith(n)))", A); ready(pg); click(B, ".nm"); pair(B, "the other file after a removal")
            pg.evaluate("HISTORY.undo()"); ready(pg); pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate("E.files.filter(f => f.gone).length") == 0, "the removal undone"
            click(A, ".nm"); pair(A, "the file is back"); click(A, "input"); pg.evaluate("n => removeRow(E.files.find(f => f.file.startsWith(n)))", A)
            wait_for_js(pg, "!E.files.some(f => f.file.startsWith('FullScan-0min'))", timeout=20000); ready(pg); click(B, "input"); pair(B, "the other file, the first one removed for good")
        step("the spectrum opens with the other file when the only shown one is unticked or removed", spectrum)
        # another file shown meanwhile takes the panels that wait: no second copy when the first one is back
        def twice():
            def show(name, on): pg.evaluate("([n, on]) => setVisOf(E.files.filter(f => f.file.startsWith(n) && !f.gone), on)", [name, on]); ready(pg)
            def only(kind, first, other, want, add=False):
                pg.evaluate("(() => { E.panels.slice().forEach(q => closePanel(q)); HIDDEN.clear(); setVisOf(E.files, false); })()"); ready(pg)
                show(first, True); wait_for_js(pg, f"E.panels.some(q => q.tab === '{kind}' && q._a)"); ready(pg); types = f"E.panels.filter(q => q.tab === '{kind}').sort(LAYOUT.ordine).map(q => q.type)"
                if kind == "mrm": pg.evaluate("intAll(E.panels.find(q => q.tab === 'mrm'))"); wait_for_js(pg, "E.panels.find(q => q.tab === 'mrm').ints.length > 0"); ready(pg)
                areas = f"E.panels.filter(q => q.tab === '{kind}').flatMap(q => q.ints || []).filter(i => i.file.startsWith('{first}')).length"; n = pg.evaluate(areas)
                show(first, False); assert pg.evaluate(types) == []
                if add: pg.set_input_files("#pick", str(EX / f"{other}.mzML")); wait_for_js(pg, f"UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.some(f => f.file.startsWith('{other}') && !f.gone)", 60000); ready(pg); show(first, False)
                show(other, True); wait_for_js(pg, f"E.panels.some(q => q.tab === '{kind}' && q._a)"); ready(pg); show(first, True)
                got = pg.evaluate(types); assert got == want, f"{kind}: {got}"
                assert pg.evaluate(areas) == n, f"{kind}: {n} areas of the first file -> {pg.evaluate(areas)}"
            pg.set_input_files("#pick", [str(EX / n) for n in ("MRM-Std-2.4ppm.mzML", "MRM-Std-18ppm.mzML")]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.filter(f => f.kind === 'mrm' && !f.gone).length === 2", 60000); ready(pg)
            only("mrm", "MRM-Std-2.4ppm", "MRM-Std-18ppm", ["mrm"])
            only("full", "FullScan-30min", "FullScan-0min", ["chrom", "spec"], add=True)
        step("a second file shown while the first is hidden: one copy of each panel when it is back", twice)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
