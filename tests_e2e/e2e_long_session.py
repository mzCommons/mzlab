"""A long day of work: units of work repeated many times leave nothing behind, and a file that was removed and added back stays.
A spectrum opened from a chromatogram and closed, and the settings opened and closed, give back their DOM (Chromium: nodes counted after a garbage collection).
The free of an earlier removal (6 s, history.js) does not touch a file that came back and was removed again, and a file added while its old copy is being freed is loaded again.
The list of the contaminants loads its rows as the user reaches them, not all of them one block after another."""
# covers: mzlab/web/pannelli.js, mzlab/web/settings.js, mzlab/web/lista-file.js, mzlab/web/open-now.js, mzlab/web/shell.js, mzlab/web/empty-hint.js, mzlab/web/liste.js, flow/lazy/flow-button-libraries.js, mzlab/web/tabs.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
NAMES = ["FullScan-0min.mzML", "FullScan-10min.mzML", "FullScan-30min.mzML"]
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_long_session.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8937, wd="/tmp/wd_long_session")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.set_input_files("#pick", [str(EX / n) for n in NAMES]); pg.click("#opbtn"); ready(pg)
        wait_for_js(pg, "E.panels.some(q=>q.type==='spec'&&q._a)"); ready(pg)
        LIVE = "E.files.filter(f=>!f.gone).map(f=>f.file)"
        def nodes(cdp):
            pg.evaluate("HISTORY.clear()"); hold(pg, 300)
            for _ in range(3): cdp.send("HeapProfiler.collectGarbage"); hold(pg, 60)
            return next(int(m["value"]) for m in cdp.send("Performance.getMetrics")["metrics"] if m["name"] == "Nodes")
        def flat(unit, warm=4, n=8, most=10, late=0):      # a unit never uses wait_for_selector: it returns a handle, which keeps the element alive
            """`n` more units may not add more than `most` nodes each: one kept spectrum panel is about 165, one kept settings window about 185. `late`: seconds the page may take to free them."""
            cdp = pg.context.new_cdp_session(pg); cdp.send("Performance.enable")
            for _ in range(warm): unit()
            a = nodes(cdp)
            for _ in range(n): unit()
            b, end = nodes(cdp), time.monotonic() + late
            while b - a > most * n and time.monotonic() < end: hold(pg, 500); b = nodes(cdp)
            assert b - a <= most * n, f"{(b - a) / n:.0f} nodes more after each unit ({a} -> {b})"
        def spectra():
            def unit():
                pg.evaluate("newSpec(E.panels.find(q=>q.type==='chrom'),5,5.1,E.panels.find(q=>q.type==='spec').k)"); ready(pg, settle=80)
                pg.evaluate("closePanelWithUndo(E.panels.filter(q=>q.type==='spec').pop())"); ready(pg, settle=80)
            flat(unit); assert pg.evaluate("E.panels.length") == 2
        def settings():
            def unit(): pg.click("#np-set"); wait_for_js(pg, "!!document.querySelector('#uipset')"); pg.click("#uip-x"); wait_for_js(pg, "!document.querySelector('#uipset')")
            flat(unit)
            pg.click("#np-set"); pg.wait_for_selector("#uipset"); pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#uipset') && document.activeElement.id === 'np-set'")
        def hint():
            """the hint "choose a peak" shows and hides many times on one panel while the user walks the scans"""
            out = pg.evaluate("""async () => { const m = await import(new URL('static/empty-hint.js', document.baseURI)), p = E.panels.find(q => q.type === 'spec'), s = p._ac.signal; let n = 0;
              const add = s.addEventListener, rem = s.removeEventListener; s.addEventListener = function (...a) { n++; return add.apply(this, a); }; s.removeEventListener = function (...a) { n--; return rem.apply(this, a); };
              try { for (let i = 0; i < 5; i++) { m.sync(p, { key: 'empty.note', alt: 'invented' }); m.clear(p); } return n; } finally { delete s.addEventListener; delete s.removeEventListener; } }""")
            assert out == 0, f"{out} listeners stay on the panel after its hints have gone"
        def chain():
            """a closed panel leads to no other panel: its mate, its chips and the last active panel of the tab are let go"""
            pg.evaluate("window.__c = newSpec(E.panels.find(q=>q.type==='chrom'),5,5.1,E.panels.find(q=>q.type==='spec').k); setActive(__c)"); ready(pg)
            assert pg.evaluate("__c.el.querySelectorAll('.ppair').length > 0"), "the spectrum shows the chip of its chromatogram"
            pg.evaluate("closePanelWithUndo(__c)"); ready(pg)
            assert pg.evaluate("[!__c._mate, __c.el.querySelectorAll('.ppair').length === 0, !Object.values(E.activeBy || {}).includes(__c), !E.panels.some(q => q._mate === __c)]") == [True] * 4
            pg.evaluate("delete window.__c")
        def collected():
            """a panel that was open during a garbage collection is freed too when it closes (WebKit kept every one of them: AbortSignal.any)"""
            pg.evaluate("window.__gone = []")
            for t in ("chrom", "chrom", "chrom", "map", "map"):
                pg.evaluate("t => { const p = addPanel(t, {}); __gone.push(new WeakRef(p)); }", t); ready(pg); pg.request_gc()
                pg.evaluate("closePanel(E.panels[E.panels.length - 1])"); ready(pg, settle=80)
            pg.evaluate("HISTORY.clear()"); left = 5
            for _ in range(20):
                pg.request_gc(); hold(pg, 150); left = pg.evaluate("__gone.filter(w => w.deref()).length")
                if left <= 1: break
            assert left <= 1, f"{left} of 5 closed panels still in memory"      # the last one can be held by the page for a while (last key, last drag)
        def sessions():
            """all the files removed and high-resolution ones opened again: the starting layout of the session before is let go (the list of the automatic layouts held its panels)"""
            hr = [str(EX / n) for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")]
            def unit():
                pg.evaluate("removeAllFiles()"); wait_for_js(pg, "!E.files.some(f => !f.gone) && !E.panels.length"); pg.locator("#pick").set_input_files(hr)
                wait_for_js(pg, "E.files.filter(f => !f.gone).length === 4 && OPENNOW.busy() === 0 && E.panels.length > 2", 60000); hold(pg, 800)
            flat(unit, warm=2, n=4, most=100, late=12)      # one kept session is about 700; the notice «Removed · Undo» holds each one for 6 s, so a quick machine counted four of them
        step("a panel open during a garbage collection is freed when it closes", collected)
        def came_back():
            """a file picked while the engine starts, that the saved session brings back at the same time: its waiting row goes (same name and size: nothing to load, and the row stayed for good)"""
            rows = pg.evaluate("""async () => { const all = ST.files, f = all[0], get = Object.getOwnPropertyDescriptor(AVVIO, "stato"), pr = AVVIO.pronto, seen = [];
              const state = () => CONVROWS.rows.filter(r => r.name === f.name).map(r => r.state).join() || "none";
              CONVROWS.clearDone(); ST.files = all.slice(1); Object.defineProperty(AVVIO, "stato", { configurable: true, value: "pending" });
              AVVIO.pronto = async () => { seen.push(state()); ST.files = all; return true; };
              try { await upload([new File([new Uint8Array(f.size)], f.name)]); } finally { Object.defineProperty(AVVIO, "stato", get); AVVIO.pronto = pr; ST.files = all; }
              return seen.concat(state()); }""")
            assert rows == ["engine", "none"], rows
        step("a file picked at the start that the saved session also brings back leaves no waiting row", came_back)
        def watched():
            """an element taken off the page while hidden gets no resize event: FRAME.ro must not keep it (the scan list of closed spectra stayed)"""
            pg.evaluate("window.__gone = Array.from({length: 5}, () => { const d = document.createElement('div'); d.hidden = true; document.body.append(d); FRAME.ro(d, () => d.id); d.remove(); return new WeakRef(d); })")
            for _ in range(20):
                pg.request_gc(); hold(pg, 100)
                if pg.evaluate("__gone.filter(w => w.deref()).length") <= 1: return
            raise AssertionError("FRAME.ro keeps elements that left the page")
        step("a watched element that left the page while hidden is freed", watched)
        def contaminants():
            rows = "document.querySelectorAll('#sb-panel-lists #lst-tbody tr:not(#lst-more)').length"
            pg.evaluate("BARRA.setTab('lists')"); wait_for_js(pg, rows + " > 0"); hold(pg, 1000)
            n = pg.evaluate(rows); assert 0 < n <= 200, f"{n} rows loaded with the table still at its start"
            pg.evaluate("document.querySelector('#sb-panel-lists #lst-more').scrollIntoView()"); wait_for_js(pg, f"{rows} > {n}")
            hold(pg, 600); m = pg.evaluate(rows); assert m <= n + 200, f"{m} rows after one scroll to the end"
            pg.evaluate("BARRA.setTab('file')"); ready(pg)
        def flow_pages():
            """each visit of the settings of Flow makes a box of the installed libraries: the closed ones are freed (a window listener of each kept the whole page and its results)"""
            wait_for_js(pg, "!!window.TPLAZY", 60000); pg.evaluate("TPLAZY.load('flow-button.js', 'flow-button-libraries.js')")      # no visit: the site of this job can lack the planner module
            pg.evaluate("window.__gone = Array.from({length: 5}, () => { const b = QTOOLS.guided.libraries(() => {}).box; document.body.append(b); b.remove(); return new WeakRef(b); })")
            for _ in range(20):
                pg.request_gc(); hold(pg, 100); left = pg.evaluate("__gone.filter(w => w.deref()).length")
                if left <= 1: break
            assert left <= 1, f"{left} of 5 closed boxes still in memory"
        step("the closed pages of Flow are freed", flow_pages)
        step("a hint shown and hidden again and again leaves no listener on its panel", hint)
        step("a closed panel leads to no other panel", chain)
        step("the list of the contaminants loads its rows only when they are reached", contaminants)
        if BROWSER == "chromium":
            step("a spectrum opened and closed again and again leaves nothing in memory", spectra)
            step("the settings opened and closed with the mouse leave nothing in memory; Esc still closes them", settings)
        def twice():
            """removed, added back, removed again: the timer of the first removal ends in the middle of the undo window of the second one"""
            name = NAMES[1]; pg.evaluate("HISTORY.clear()")
            rm = "removeFile(E.files.find(f=>f.file===%r))" % name
            pg.evaluate("window.__t0 = performance.now(); " + rm); hold(pg, 1000)
            pg.set_input_files("#pick", [str(EX / name)]); wait_for_js(pg, f"{LIVE}.length === 3")
            wait_for_js(pg, "performance.now() - __t0 > 3500"); pg.evaluate(rm); wait_for_js(pg, f"{LIVE}.length === 2")
            wait_for_js(pg, "performance.now() - __t0 > 7000"); ready(pg)
            pg.evaluate("HISTORY.undo()"); ready(pg)
            assert name in pg.evaluate(LIVE), "the undo of the second removal gives the file back"
            assert pg.evaluate("fetch('api/session').then(r=>r.json()).then(j=>j.session.map(s=>s.file))").count(name) == 1, "the engine still has the file"
        step("removed, added back, removed again: the undo still works after the first removal has ended", twice)
        def meanwhile():
            """the user adds the file in the very moment its old copy is freed (held open here: with a large file it lasts longer)"""
            name = NAMES[2]; pg.evaluate("HISTORY.clear()")
            pg.evaluate("""() => { const f = window.fetch; window.__fetch = f; window.__free = 0; window.fetch = (u, o) => String(u).includes('api/remove') ? (window.__free = 1, f(u, o).then(async r => { await new Promise(k => { window.__go = k; }); return r; })) : f(u, o); }""")
            pg.evaluate("removeFile(E.files.find(f=>f.file===%r))" % name); wait_for_js(pg, "window.__free === 1 && !!window.__go", 15000)
            pg.locator("#pick").set_input_files([str(EX / name)]); hold(pg, 400); pg.evaluate("window.fetch = __fetch; __go()")
            wait_for_js(pg, f"{LIVE}.length === 3", 15000); loaded(pg); ready(pg)
            assert name in pg.evaluate(LIVE) and pg.evaluate("ST.files.map(f=>f.name)").count(name) == 1
        step("a file added while its old copy is being freed is loaded again", meanwhile)
        step("the panels of a session whose files were all removed are freed when the next one opens", sessions)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
