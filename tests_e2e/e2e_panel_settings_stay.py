"""What the user set on a panel stays: the smoothing of an MRM chart (reload, undo of a close, saved layout), the locked intensity scale of a spectrum (undo of a zoom),
the MS2 panels of a file (‹ › to another file and back). After a click on a spectrum the arrows walk its scans, also before the chromatogram has a cursor."""
# covers: mzlab/web/hidden-panels.js, mzlab/web/history.js, mzlab/web/view-layout.js
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8968, wd="/tmp/wd_panel_settings_stay")
def opened(p, names):
    pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
    pg.set_input_files("#pick", [str(EX / n) for n in names]); pg.click("#opbtn"); ready(pg)
    wait_for_js(pg, f"E.files.filter(f => !f.gone).length >= {len(names)} && E.panels.some(q => q.el && q._a)"); ready(pg); return pg
try:
    with sync_playwright() as p:
        pg = opened(p, ["MRM-Std-2.4ppm.mzML", "MRM-Std-18ppm.mzML"])
        MRM = "E.panels.find(q => q.type === 'mrm')"
        def smoothing():
            pg.evaluate(f"setActive({MRM})"); pg.evaluate("BARRA.commands.find(c => c.id === 'smooth').run()"); assert pg.evaluate(MRM + ".smooth") is True
            pg.evaluate("HISTORY.undo()"); assert pg.evaluate(MRM + ".smooth") is False, "the command of the search box is a step of the undo"
            pg.evaluate("HISTORY.redo()"); assert pg.evaluate(MRM + ".smooth") is True
            pg.locator(".pnl.mrm .x").first.click(); wait_for_js(pg, "!" + MRM); pg.evaluate("HISTORY.undo()"); wait_for_js(pg, MRM + "?._a")
            assert pg.evaluate(MRM + ".smooth") is True, "closed and opened again"
        step("smoothing of an MRM chart: undo of the command, undo of a close", smoothing)
        def layout():
            pg.evaluate("loadScript('m:view-layout.js')"); wait_for_js(pg, "!!window.VIEWLAYOUT")
            text = pg.evaluate("JSON.stringify(VIEWLAYOUT.capture('a'))"); tr = pg.evaluate(MRM + ".tr"); assert len(tr) == 2, tr
            old = json.loads(text); d = old["panels"][0]["display"]; old["panels"][0]["trace"] = d.pop("transitions")      # as written until now
            for t in (text, json.dumps(old)):
                pg.evaluate("closePanel(" + MRM + ")"); res = pg.evaluate("t => VIEWLAYOUT.apply(t, 'current')", t); assert res["made"] == 1 and not res["problems"], res
                wait_for_js(pg, MRM + "?._a"); assert pg.evaluate(f"[{MRM}.smooth, {MRM}.tr]") == [True, tr]
        step("an MRM chart in a saved layout: it opens, with its transitions and its smoothing", layout)
        def reload():
            pg.evaluate("uiSave(true)"); ready(pg); pg.reload(); ready(pg); wait_for_js(pg, MRM + "?._a"); assert pg.evaluate(MRM + ".smooth") is True
        step("smoothing of an MRM chart: reload", reload)
        pg.context.close()

        pg = opened(p, ["HRMS-0min.mzML", "HRMS-10min.mzML"])
        SPEC = "E.panels.find(q => q.type === 'spec' && q.link != null)"
        def scans():
            # The first chart can paint before the async apex lookup has selected a scan.
            wait_for_js(pg, f"{SPEC}?.r0 != null && !{SPEC}._pre")
            # The time cursor of the chromatogram is saved (#10779): take it off, so the saved work has a spectrum and no cursor.
            pg.evaluate(f"E.panels.find(q => q.id === {SPEC}.link).cur = null; uiSave(true)"); ready(pg)
            pg.wait_for_function("""() => fetch('api/notebook').then(r => r.json()).then(d => { const ps = d.ui?.panels;
                return !!ps?.some(q => q.type === 'spec' && q.link >= 0 && q.r0 != null && ps[q.link].cur == null) })""")
            pg.reload(); ready(pg); wait_for_js(pg, f"{SPEC}?._a"); ready(pg)
            assert pg.evaluate(f"{SPEC}.r0 != null && E.panels.find(q => q.id === {SPEC}.link).cur == null"), "a spectrum and no cursor yet"
            was = pg.evaluate(f"({{ cur: E.cur, rt: {SPEC}.r0 }})"); pg.locator(f".pnl.spec canvas").first.click(position={"x": 400, "y": 60}); pg.keyboard.press("ArrowRight")
            wait_for_js(pg, f"{SPEC}.r0 > {was['rt']}"); assert pg.evaluate("E.cur") == was["cur"], "the file is the same"
        step("after a click on the spectrum the arrow goes to the next scan, not to the next file", scans)
        def locked():
            pg.evaluate(f"toggleLock({SPEC})"); wait_for_js(pg, f"{SPEC}.lock?.ymax"); ready(pg)
            pg.evaluate(f"(() => {{ const s = {SPEC}; pushZh(s); s.zoom = [310, 330]; draw(s); }})()"); ready(pg); pg.evaluate("HISTORY.undo()"); ready(pg)
            assert pg.evaluate(f"!!{SPEC}.lock?.ymax && !{SPEC}.zoom"), "a zoom undone keeps the lock"
            pg.evaluate(f"(() => {{ const s = {SPEC}; pushZh(s); zoomYTo(s, 0, s._a.yfull[1] / 3); }})()"); ready(pg); assert pg.evaluate(f"!{SPEC}.lock && !!{SPEC}.zoomY"), "a zoom of the scale frees it"
            pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(f"!!{SPEC}.lock && !{SPEC}.zoomY"), "and its undo locks it again"
            pg.evaluate(f"toggleLock({SPEC})"); ready(pg); assert pg.evaluate(f"!{SPEC}.lock")
        step("the locked intensity scale stays when a zoom is undone", locked)
        def other_file():
            pg.locator(".pnl.chrom canvas").first.dblclick(position={"x": 700, "y": 120}); wait_for_js(pg, "E.panels.filter(q => q.type === 'spec').length === 3"); ready(pg)      # a spectrum held at its time, with its MS2
            shape = "[...E.panels].sort(LAYOUT.ordine).map(q => [q.type, q.level || 1, Math.round(q.y), (q.zoom || []).join()].join('|'))"
            pg.evaluate("(() => { const m = E.panels.find(q => q.level > 1); m.zoom = [100, 200]; draw(m); })()"); ready(pg); want = pg.evaluate(shape); file = pg.evaluate("E.cur")
            pg.click("#fnext"); ready(pg); assert pg.evaluate("E.cur") != file; pg.click("#fprev"); ready(pg)
            assert pg.evaluate("E.cur") == file; got = pg.evaluate(shape); assert got == want, f"{want} -> {got}"
        step("the MS2 panels of a file are back after a look at another file", other_file)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
