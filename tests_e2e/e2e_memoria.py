"""Saved memory (localStorage + notebook) survives a reload, a damaged copy never stops the page, two tabs do not overwrite each other,
and a direct address (#/draw, Cmd+Shift+R) shows the editor with the saved options (formula and mass under the structure)."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_memoria.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
LAB = "(()=>{const g=document.querySelector('#kframe').contentDocument.querySelector('#mzlab-labels');return g?g.childNodes.length:-1})()"
KEYS = ["mzlab.a11y", "mzlab.bench.info", "mzlab.bar.hr", "mzlab.bar.side", "mzlab.bar.lr", "mzlab.blank", "mzlab.comp", "mzlab.contaminants",
        "mzlab.contaminants.excluded", "mzlab.contaminants.on", "mzlab.draw.boxes", "mzlab.draw.tools", "mzlab.fair", "mzlab.flgrp",
        "mzlab.lib.folder", "mzlab.lib.thresholds", "mzlab.lists.active", "mzlab.lr", "mzlab.map", "mzlab.pca",
        "mzlab.peaks", "mzlab.pool", "mzlab.prefs", "mzlab.profile", "mzlab.qaqc", "mzlab.reference", "mzlab.tunit", "mzlab.unopen", "mzlab.upd.last", "mzlab-labels", "mzlab-theme"]
BAD = ["{", "null", "[]", "123", '"x"', '{"a":1}', "[1,2,3]", "undefined", "x" * 5000]
r = Run(port=8997, wd="/tmp/wd_memoria")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        stage(pg, [mz(f) for f in FILES[:2]]); pg.click("text=Load data"); ready(pg)
        def drawing_back():
            pg.click("#nav [data-v=draw]"); pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
            pg.evaluate(f"{KJ}.addFragment('CCO')"); pg.wait_for_function(f"{KJ}.editor.struct().atoms.size===3", timeout=90000)
            open_editor(pg); pg.uncheck("#lb-m"); pg.wait_for_function("async()=>{const n=await (await fetch('api/notebook')).json();return n.labM===false}")                   # only the formula stays on
            pg.reload(); pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000); pg.wait_for_function(f"{KJ}.editor.struct().atoms.size===3 && " + LAB + "===1", timeout=90000)  # Ketcher boots again in the reloaded page: slow on a shared runner
            assert pg.evaluate("S.view") == "draw" and not pg.evaluate("document.querySelector('#v-draw').hidden")
            assert pg.is_checked("#lb-f") and not pg.is_checked("#lb-m"), "the saved options are applied at start"
            assert pg.evaluate(f"{KJ}.editor.struct().atoms.size") == 3, "the drawing is back"
            assert pg.evaluate(LAB) == 1, pg.evaluate(LAB)                   # one structure, one line (formula only)
        step("reload on #/draw: editor, drawing, saved options and labels are back", drawing_back)
        def quick_draw_labels():
            pg.evaluate(f"{KJ}.setMolecule('')"); pg.wait_for_function(f"{KJ}.editor.struct().atoms.size===0")
            open_editor(pg); pg.check("#lb-m"); pg.fill("#ex-smi", "CCO"); pg.click("#ex-load"); pg.wait_for_function(LAB + "===2")
            assert pg.evaluate(LAB) == 2, pg.evaluate(LAB)                   # formula and mass appear at once, without clicking the options again
        step("Quick draw: the labels under the new structure appear by themselves", quick_draw_labels)
        # the vendored sketcher throws this one while its page is replaced by the next reload (its own mount, not our code): ignored by message AND script
        sketcher_teardown = lambda e: "reading 'render'" in e[1] and "/vendor/ketcher/" in e[1]
        def damaged_keys():
            n = 0
            for bad in BAD:
                pg.evaluate("([ks,v])=>{ks.forEach(k=>{try{localStorage.setItem(k,v)}catch(_){}})}", [KEYS, bad])
                errs0 = len(r.errs); pg.reload(); pg.wait_for_function("window.qqReady===true", timeout=90000); frames(pg, 10)
                new = [e for e in r.errs[errs0:] if e[0] == "pageerror" and not sketcher_teardown(e)]
                assert not new, (bad[:20], new[:2]); n += 1
            pg.evaluate("([ks])=>{ks.forEach(k=>localStorage.removeItem(k))}", [KEYS])
        step("every saved key damaged in nine ways: the page still starts, no script error", damaged_keys)
        def damaged_notebook():
            for bad in ["[1,2]", "null", '"x"', '{"ui":{"panels":5,"files":"a"},"session":"x"}', '{"session":[1,null,{"file":3}]}']:
                pg.evaluate("b=>fetch('api/notebook',{method:'POST',body:b})", bad)
                errs0 = len(r.errs); pg.goto(f"http://127.0.0.1:{r.port}/"); pg.wait_for_function("window.qqReady===true", timeout=90000); frames(pg, 10)
                new = [e for e in r.errs[errs0:] if e[0] == "pageerror" and not sketcher_teardown(e)]
                assert not new, (bad[:30], new[:2])
        step("a damaged notebook never stops the page", damaged_notebook)
        def two_tabs():
            pg.evaluate("fetch('api/notebook',{method:'POST',body:'{}'})")
            ctx = r.b.new_context(viewport={"width": 1440, "height": 900})
            ctx.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            a, q = ctx.new_page(), ctx.new_page()
            for t in (a, q): t.goto(f"http://127.0.0.1:{r.port}/#/draw"); t.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
            a.click("#ex-open"); a.fill("#ex-name", "tab_a"); a.dispatch_event("#ex-name", "change"); a.click("#ex-cancel"); a.wait_for_function("async()=>{const n=await (await fetch('api/notebook')).json();return n.drawName==='tab_a'}")
            q.click("#draw-editor"); q.select_option("#lb-dec", "2"); q.wait_for_function("async()=>{const n=await (await fetch('api/notebook')).json();return n.labDec===2}")       # the second tab never saw the name written by the first
            nb = a.evaluate("fetch('api/notebook').then(r=>r.json())")
            assert nb.get("drawName") == "tab_a" and nb.get("labDec") == 2, nb
            ctx.close()
        step("two tabs: each one's change is kept, the other tab's is not undone", two_tabs)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
