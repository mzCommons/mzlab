"""The toolbar of Data on a tablet (emulated, touch). Turning the tablet hides the docked side panel, so the arrows of the file selector stay free; a GC-MS file,
which adds the MS² search button to the bar, leaves Files free too. The plots at their automatic heights take those of the new position; one resized by hand stays.
A box open over a panel comes back inside the narrower page.
In Drawing the cards open in view on an upright tablet, and a structure stays whole and centred when the tablet turns. A control is free when three points of its width answer to a tap.
Run from the repo root: python3 tests_e2e/e2e_tablet_turn.py"""
# covers: mzlab/web/touch.js, mzlab/web/barra.js, mzlab/web/closable.js, mzlab/web/tabs.js, mzlab/web/disegno-pannelli.js, mzlab/web/disegno-tablet.js, mzlab/web/app-panels.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
SKIP_TOUR = "['lr','hr'].forEach(k => localStorage.setItem('mzlab.tour.' + k, JSON.stringify({state: 'skipped'})))"
FREE = """s => { const e = document.querySelector(s), r = e.getBoundingClientRect();
  return r.width > 0 && [.12, .5, .88].every(f => e.contains(document.elementFromPoint(r.left + r.width * f, r.top + r.height / 2))); }"""
r = Run(port=9281, wd="/tmp/wd_tablet_turn")
try:
    with sync_playwright() as p:
        r.b = p.chromium.launch()
        def page(w, h, *names):
            c = r.b.new_context(viewport={"width": w, "height": h}, has_touch=True, is_mobile=True, reduced_motion="reduce"); c.add_init_script(SKIP_TOUR)
            pg = c.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
            pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
            pg.set_input_files("#pick", [str(EX / n) for n in names])
            wait_for_js(pg, f"typeof E !== 'undefined' && E.files.filter(f => !f.gone).length >= {len(names)} || document.querySelector('#opbtn')?.checkVisibility()", 60000)
            if pg.locator("#opbtn").is_visible(): pg.tap("#opbtn")
            wait_for_js(pg, "E.panels.length > 0", 60000); ready(pg)
            return pg
        def turn():
            pg = page(1180, 820, "HRMS-0min.mzML", "HRMS-10min.mzML")
            shown = "document.querySelector('#v-data').classList.contains('sb-open')"
            assert pg.evaluate(shown), "the side panel is open in landscape"
            for i in range(2):
                pg.focus("#addf" if i else "#nav [data-v=data]")
                pg.set_viewport_size({"width": 820, "height": 1180}); hold(pg, 600)
                assert not pg.evaluate(shown), "portrait: the side panel hides"
                target = "#sb-toggle" if i else "#nav [data-v=data]"
                assert pg.locator(target).evaluate("e => e === document.activeElement"), target
                for s in ("#fprev", "#fnext", "#sb-toggle"): assert pg.evaluate(FREE, s), f"portrait: {s} is covered"
                pg.set_viewport_size({"width": 1180, "height": 820}); hold(pg, 600)
                assert pg.evaluate(shown), "back in landscape: the side panel returns"
            pg.focus("#addf")
            pg.set_viewport_size({"width": 820, "height": 1180}); hold(pg, 600)
            pg.keyboard.press("Enter")
            wait_for_js(pg, shown)
            assert pg.is_visible("#addf"), "Enter reopens Files"
            pg.context.close()
        step("turning the tablet hides the docked side panel and leaves the file arrows free", turn)
        def heights():
            H = "tabPanels().map(p => p.h)"; turned = "h => JSON.stringify(tabPanels().map(p => p.h)) === JSON.stringify(h)"
            up = page(820, 1180, "HRMS-0min.mzML"); hold(up, 1500); tall = up.evaluate(H); up.context.close()
            pg = page(1180, 820, "HRMS-0min.mzML"); hold(pg, 1500); low = pg.evaluate(H)
            assert len(low) == len(tall) and sum(tall) > sum(low) + 200, (low, tall)
            for size, want in (((820, 1180), tall), ((1180, 820), low)):      # as the file opened in that position
                pg.set_viewport_size({"width": size[0], "height": size[1]}); hold(pg, 900)
                assert pg.evaluate(turned, want), (size, pg.evaluate(H), want)
                gaps = pg.evaluate("tabPanels().sort((a, b) => a.y - b.y).map((p, i, l) => i ? p.y - l[i - 1].y - l[i - 1].h : 0)")
                assert max(gaps) <= pg.evaluate("pnlGap()") and min(gaps) >= 0, gaps
                assert pg.evaluate("tabPanels().every(p => Math.abs(p.el.offsetHeight - p.h) <= 1 && p.cv.height >= p.cv.clientHeight - 1)"), "a plot is not drawn at its new height"
            pg.evaluate("(p => { p.h = 260; apply(p); relayout(); fitHost(); })(tabPanels()[0])"); hold(pg, 300); mine = pg.evaluate(H)
            pg.set_viewport_size({"width": 820, "height": 1180}); hold(pg, 900)
            assert pg.evaluate(turned, mine), ("a height set by hand changed", mine, pg.evaluate(H))
            hold(pg, 700); pg.reload(); ready(pg); wait_for_js(pg, f"tabPanels().length === {len(mine)}", 60000); hold(pg, 1500)      # the saved session comes back
            assert pg.evaluate(turned, mine), ("the saved heights are not back", mine, pg.evaluate(H))
            for size in ((1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": size[0], "height": size[1]}); hold(pg, 900)
                assert pg.evaluate(turned, mine), ("a height of a saved session changed", size, mine, pg.evaluate(H))
            pg.context.close()
        step("turning the tablet gives the plots the heights of the new position, not those set by hand", heights)
        def popup():
            """a box open over a panel keeps its place from the wide page: upright it must come back inside"""
            pg = page(1180, 820, "HRMS-0min.mzML", "HRMS-10min.mzML"); pg.evaluate("document.querySelector('#sb-toggle').click()"); ready(pg)
            pg.evaluate("document.querySelector('.pnl [data-o=cinfo]').click()"); box = "document.querySelector('.pnl .corrbar:not([hidden])')"
            pg.evaluate(f"(() => {{ const m = {box}; m.style.left = m.closest('.pnl').clientWidth - m.offsetWidth - 8 + 'px'; }})()")      # where a button at the right end puts it
            pg.set_viewport_size({"width": 820, "height": 1180})
            wait_for_js(pg, f"(() => {{ const r = {box}.getBoundingClientRect(); return r.left >= 0 && r.right <= 820 && document.documentElement.scrollWidth <= 820; }})()", 5000)
            pg.context.close()
        step("a box open over a panel stays on the page when the tablet turns", popup)
        def values():
            """a tap leaves the line and the box of the values on the chart: they stand at a place of the old width"""
            pg = page(820, 1180, "HRMS-0min.mzML", "HRMS-10min.mzML")
            x, y = pg.evaluate("(() => { const r = E.panels.find(p => p.type === 'chrom').cv.getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()"); pg.touchscreen.tap(x, y)
            shown = "E.panels.some(p => p.vl && !p.vl.hidden || p.tip && !p.tip.hidden)"
            wait_for_js(pg, shown, 5000); hold(pg, 400); assert pg.evaluate(shown), "the values stay after the tap"
            pg.set_viewport_size({"width": 1180, "height": 820}); hold(pg, 600)
            assert not pg.evaluate(shown), "landscape: the line and the box are still at the old place"
            pg.context.close()
        step("the values of a tap leave the chart when the tablet turns", values)
        def gcms(w, h):
            pg = page(w, h, "GC-EI.mzML"); hold(pg, 500)
            assert pg.evaluate(FREE, "#sb-toggle"), f"Files is covered at {w} px"
            pg.context.close()
        for w, h in ((768, 1024), (820, 1180)): step(f"a GC-MS file leaves Files free at {w} px", lambda: gcms(w, h))
        # the structure with its labels in the canvas: how far its middle is from the middle of the canvas, free room at the narrowest side, zoom, place of the cards
        LOOK = """() => { const k = document.querySelector('#kframe').contentWindow.ketcher, r = k.editor.render, m = r.paper.canvas.getScreenCTM(), c = r.clientArea.getBoundingClientRect(), s = r.options.microModeScale;
          const b = r.ctab.getVBoxObj(), x = [b.p0.x, b.p1.x].map(v => m.e + m.a * v * s - c.left), y = [b.p0.y, b.p1.y].map(v => m.f + m.d * v * s - c.top), a = document.querySelector('#v-draw aside').getBoundingClientRect();
          return { dx: (x[0] + x[1] - c.width) / 2, dy: (y[0] + y[1] - c.height) / 2, room: Math.min(x[0], c.width - x[1]), zoom: k.editor.zoom(), aside: a.width ? [a.left, a.top, a.width] : null }; }"""
        def rest(pg):
            last = None
            for _ in range(40):
                hold(pg, 120); now = pg.evaluate(LOOK)
                if now == last: return now
                last = now
            raise AssertionError(("never at rest", last))
        def draw(w, h, smiles):
            c = r.b.new_context(viewport={"width": w, "height": h}, has_touch=True, is_mobile=True, reduced_motion="reduce"); c.add_init_script(SKIP_TOUR)
            pg = c.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e)))); pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
            pg.tap("#nav [data-v=draw]"); wait_for_js(pg, "!!window.TPDraw && TPDraw.ready()", 60000); pg.evaluate("s => TPDraw.load(s)", smiles)
            wait_for_js(pg, "document.querySelector('#kframe').contentWindow.ketcher.editor.struct().atoms.size > 5"); rest(pg)
            return pg
        def middle(at, what): assert abs(at["dx"]) <= 2 and abs(at["dy"]) <= 2, (what, at)
        def cards(w, h):
            pg = draw(w, h, "CCOc1ccccc1"); assert rest(pg)["aside"] is None, "upright the cards start hidden"
            pg.evaluate("document.querySelector('#kframe').contentWindow.ketcher.editor.centerStruct()"); rest(pg)
            pg.tap("#sb-toggle"); a = rest(pg)
            assert a["aside"] and a["aside"][0] == 0 and a["aside"][1] < 150 and a["aside"][2] < w / 2, ("the cards are not in view", a)
            names = pg.evaluate("[...document.querySelector('#kframe').contentDocument.querySelectorAll('[data-testid=copy-button-dropdown-triangle]')].map(t => t.getAttribute('aria-label') || '')")
            assert all(names) and len(set(names)) == len(names) and (w > 768 or len(names) == 2), ("the triangles of the editor bar need a name each", names)
            middle(a, "cards shown"); pg.tap("#sb-toggle"); b = rest(pg)
            assert b["aside"] is None and pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), b
            middle(b, "cards hidden"); pg.context.close()
        for w, h in ((820, 1180), (768, 1024)): step(f"Drawing at {w} px: Show panels opens the cards in view", lambda: cards(w, h))
        def whole():
            pg = draw(1180, 820, "CCCCCCCCCCCCCCCCCCCCCC(=O)OCC"); pg.tap("#sb-toggle"); a = rest(pg); assert a["aside"] is None and a["room"] >= 0, a
            for w, h in ((820, 1180), (1180, 820)):
                pg.set_viewport_size({"width": w, "height": h}); b = rest(pg)
                assert b["room"] >= 0, ("the structure is cut", w, b)
                middle(b, w)
            assert b["zoom"] == a["zoom"], ("back to the first position", a, b)
            pg.evaluate("document.querySelector('#kframe').contentWindow.ketcher.editor.zoom(2)"); rest(pg)
            pg.set_viewport_size({"width": 820, "height": 1180}); c = rest(pg); assert c["zoom"] == 2, ("the zoom the person chose stays", c)
            middle(c, "enlarged"); pg.context.close()
        step("turning the tablet in Drawing keeps the structure whole and centred, and the zoom the person chose", whole)
        def tap():
            """a tap on an atom near the edge of an enlarged drawing: the editor scrolls there while the mouse is down, so a lost release never ends"""
            pg = draw(1180, 820, "Cc1ccccc1O"); at = """() => { const f = document.querySelector('#kframe'), e = f.contentWindow.ketcher.editor, r = e.render, q = e.struct().atoms.get(0).pp, s = r.options.microModeScale, m = r.paper.canvas.getScreenCTM(), b = f.getBoundingClientRect();
              return { x: b.left + m.e + m.a * q.x * s, y: b.top + m.f + m.d * q.y * s, top: r.viewBox.minY, picked: e.selection()?.atoms || [] }; }"""
            pg.evaluate("(() => { const e = document.querySelector('#kframe').contentWindow.ketcher.editor; e.zoom(4); e.centerStruct(); e.tool('select'); e.render.setViewBox(v => ({ ...v, minY: v.minY + 25 })); })()"); rest(pg)
            a = pg.evaluate(at); pg.touchscreen.tap(a["x"], a["y"]); hold(pg, 400); b = pg.evaluate(at); hold(pg, 600); c = pg.evaluate(at)
            assert b["picked"] == [0], ("the tap picks the atom", b)
            assert b["top"] == c["top"] and abs(b["top"] - a["top"]) < 20, ("the drawing runs away", a, b, c)
            pg.context.close()
        step("a tap near the edge of an enlarged drawing does not make it run away", tap)
        step("no page error", lambda: r.errs and (_ for _ in ()).throw(AssertionError(r.errs[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
