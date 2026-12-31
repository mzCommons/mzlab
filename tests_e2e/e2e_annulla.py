"""HISTORY (history.js): Ctrl/Cmd+Z undoes the last action of the visible tab (zoom, integration, smoothing), Shift+Ctrl+Z / Ctrl+Y redo it;
text fields keep the browser undo; an empty stack says so."""
# covers: mzlab/web/integrazioni-manuali.js, mzlab/web/history.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
XP = "E.panels.find(p=>p.type==='xic')"
r = Run(port=8884, wd="/tmp/wd84")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); wait_for_js(pg, f"!!({XP}&&{XP}._a&&{XP}._a.sr&&{XP}._a.sr.length)")
        pg.evaluate(f"(()=>{{const p={XP};setActive(p);p.imode=null;p.el.scrollIntoView({{block:'center'}})}})()")
        zoom = lambda: pg.evaluate(f"{XP}.zoom")
        nint = lambda: pg.evaluate(f"{XP}.ints.length")
        mod = "Meta" if pg.evaluate("/Mac/.test(navigator.platform)") else "Control"
        def key(k): pg.keyboard.press(k)
        def until(expr): wait_for_js(pg, expr)
        def seq():
            pg.evaluate(f"(()=>{{const p={XP};pushZh(p);p.zoom=[13,17];draw(p)}})()")
            pg.evaluate(f"(()=>{{const p={XP};addInt(p,p._a.sr[0],13.9,14.6)}})()")
            assert nint() == 1 and zoom() == [13, 17]
            key(f"{mod}+z"); until(f"{XP}.ints.length==0"); assert zoom() == [13, 17], "first Ctrl+Z: the integration"
            key(f"{mod}+z"); until(f"{XP}.zoom===null"); assert zoom() is None, "second Ctrl+Z: the zoom"
            key(f"{mod}+Shift+z"); until(f"{XP}.zoom&&{XP}.zoom[0]==13"); assert zoom() == [13, 17], "Shift+Ctrl+Z redoes the zoom"
            key("Control+y"); until(f"{XP}.ints.length==1"); assert nint() == 1, "Ctrl+Y redoes the integration"
        step("zoom, integration: undo twice, redo twice", seq)
        def cut():
            key(f"{mod}+z"); until(f"{XP}.ints.length==0")
            pg.evaluate(f"(()=>{{const p={XP};pushZh(p);p.zoom=[14,16];draw(p)}})()")
            key(f"{mod}+Shift+z"); until("document.getElementById('sb-live').textContent!==''"); assert nint() == 0 and zoom() == [14, 16], "a new action cuts the redo"
        step("a new action cuts the redo", cut)
        def smooth():
            before = pg.evaluate(f"!!{XP}.smooth")
            bar(pg, ".pnl.xic", "smooth"); until(f"!!{XP}.smooth!=={str(before).lower()}")
            key(f"{mod}+z"); until(f"!!{XP}.smooth==={str(before).lower()}")
        step("smoothing is undoable", smooth)
        def field():
            pg.evaluate("(()=>{const i=document.createElement('input');i.id='tmpin';document.body.appendChild(i);i.focus();window._dp=null;addEventListener('keydown',e=>{window._dp=e.defaultPrevented},false)})()")
            pg.keyboard.press(f"{mod}+z"); until("window._dp!==null")
            assert pg.evaluate("window._dp") is False, "inside a text field the browser keeps Ctrl+Z"
            pg.evaluate("document.getElementById('tmpin').remove()")
        step("Ctrl+Z in a text field stays the browser's", field)
        def empty():
            pg.evaluate("HISTORY.clear()"); pg.evaluate("document.activeElement&&document.activeElement.blur()")
            key(f"{mod}+z"); until("/Niente|Nothing/.test(document.getElementById('sb-live').textContent)"); t = pg.inner_text("#sb-live"); assert "Nothing to undo" in t or "Nothing to undo" in t, t
            assert pg.evaluate("document.getElementById('np-undo').disabled") is True
        step("empty stack: short notice, button disabled", empty)
        def nokey():
            # autofill and synthetic events can fire keydown/keyup with key undefined: no handler may throw
            n = len(r.errs)
            pg.evaluate("for (const t of ['keydown','keyup']) for (const el of [document, document.body]) el.dispatchEvent(new Event(t, {bubbles: true}))")
            assert not [e for e in r.errs[n:] if e[0] == "pageerror"], r.errs[n:]
        step("keydown without key does not throw", nokey)
        def freed():
            """A closed panel stays in the undo stack as its id only: maps opened, zoomed and closed (by a step or by the X) are collected, and the undo still opens one with its zoom."""
            cdp = pg.context.new_cdp_session(pg)
            pg.evaluate("window.__closed = []")
            for i in range(4):
                pg.click("#np-map"); wait_for_js(pg, "E.panels.some(p=>p.type==='map'&&p._ro&&p._a)"); ready(pg)
                pg.evaluate("(()=>{const p=E.panels.find(p=>p.type==='map');pushZh(p);p.zoom=[13,17];draw(p);__closed.push(new WeakRef(p))})()"); ready(pg)
                key(f"{mod}+z"); until("E.panels.find(p=>p.type==='map').zoom===null"); key(f"{mod}+Shift+z"); until("!!E.panels.find(p=>p.type==='map').zoom")
                pg.evaluate(("closePanelWithUndo" if i % 2 else "closePanel") + "(E.panels.find(p=>p.type==='map'))"); ready(pg)
            # the last closed panel may still be held by the page that is on screen (link between panels); the older ones have nobody
            def gone():
                cdp.send("HeapProfiler.collectGarbage"); return pg.evaluate("__closed.slice(0,-1).filter(w=>w.deref()).length") == 0
            for _ in range(20):
                if gone(): break
                hold(pg, 250)
            assert gone(), "closed maps are still in memory"
        if BROWSER == "chromium": step("closed panels leave the memory, the undo stack keeps their id", freed)
        def flow_page():
            pg.evaluate(f"()=>{{const p={XP}; HISTORY.clear(); p.zoom=null; pushZh(p); p.zoom=[13,17]; draw(p)}}")
            pg.click("#nav [data-v=flow]")
            until("S.view==='flow' && !!document.querySelector('#flow-review[open][data-page]')")
            key(f"{mod}+z"); key("Escape")
            assert zoom() == [13, 17], "Flow must leave the Data chart alone"
            pg.click("#nav [data-v=data]")
            until("S.view==='data' && document.getElementById('v-flow').hidden")
            assert pg.locator("#flow-review[open][data-page]").count() == 1
            key(f"{mod}+z"); assert zoom() is None
            key(f"{mod}+Shift+z"); assert zoom() == [13, 17]
            pg.evaluate(f"{XP}.el.querySelector('[data-a=max]').click()")
            until(f"{XP}.el.classList.contains('max')")
            pg.evaluate("""async () => {
              await loadScript('m:new-file-watch.js');
              const d = document.createElement('dialog'); d.id = 'test-modal'; document.body.append(d); d.showModal();
              await NEWFILE.refused({version:'999', read_as:'66'}, 3000);
            }""")
            assert not pg.locator("#newfile[open]").count()
            key(f"{mod}+z"); assert zoom() == [13, 17]
            key("Escape"); pg.wait_for_selector("#newfile[open]")
            assert pg.evaluate(f"{XP}.el.classList.contains('max')"), "the dialog owns Escape"
            key("Escape"); until("!document.querySelector('#newfile[open]')")
            key("Escape"); until(f"!{XP}.el.classList.contains('max')")
        step("after Flow only a real dialog blocks Data shortcuts and the new-file question", flow_page)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
