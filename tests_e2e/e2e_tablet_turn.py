"""The toolbar of Data on a tablet (emulated, touch). Turning the tablet hides the docked side panel, so the arrows of the file selector stay free; a GC-MS file,
which adds the MS² search button to the bar, leaves Files free too. A box open over a panel comes back inside the narrower page. A control is free when three points of its width answer to a tap.
Run from the repo root: python3 tests_e2e/e2e_tablet_turn.py"""
# covers: mzlab/web/barra.js, mzlab/web/closable.js, mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
SKIP_TOUR = "['lr','hr'].forEach(k => localStorage.setItem('mzlab.tour.' + k, JSON.stringify({state: 'skipped'})))"
FREE = """s => { const e = document.querySelector(s), r = e.getBoundingClientRect();
  return r.width > 0 && [.12, .5, .88].every(f => e.contains(document.elementFromPoint(r.left + r.width * f, r.top + r.height / 2))); }"""
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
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
                pg.set_viewport_size({"width": 820, "height": 1180}); hold(pg, 600)
                assert not pg.evaluate(shown), "portrait: the side panel hides"
                for s in ("#fprev", "#fnext", "#sb-toggle"): assert pg.evaluate(FREE, s), f"portrait: {s} is covered"
                pg.set_viewport_size({"width": 1180, "height": 820}); hold(pg, 600)
                assert pg.evaluate(shown), "back in landscape: the side panel returns"
            pg.context.close()
        step("turning the tablet hides the docked side panel and leaves the file arrows free", turn)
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
        def heights():
            """the panels of the starting layout take the heights of the turned page; one sized by hand keeps its own"""
            hs = "E.panels.filter(p => p.full && p.tab === E.tab).sort((a, b) => a.y - b.y).map(p => p.h)"
            fresh = page(820, 1180, "HRMS-0min.mzML", "HRMS-10min.mzML"); hold(fresh, 600); want = fresh.evaluate(hs); fresh.context.close()
            pg = page(1180, 820, "HRMS-0min.mzML", "HRMS-10min.mzML"); hold(pg, 600); wide = pg.evaluate(hs); assert len(wide) == len(want) and sum(wide) < sum(want), (wide, want)
            pg.set_viewport_size({"width": 820, "height": 1180}); hold(pg, 600); got = pg.evaluate(hs)
            assert all(abs(a - b) <= 24 for a, b in zip(got, want)), ("upright", got, want)
            ends = pg.evaluate("(() => { const b = Math.max(...E.panels.filter(p => p.full && p.tab === E.tab).map(p => p.el.getBoundingClientRect().bottom)) + scrollY; return innerHeight - b; })()"); assert -4 <= ends < 120, ("empty under the panels", ends)
            pg.set_viewport_size({"width": 1180, "height": 820}); hold(pg, 600); back = pg.evaluate(hs); assert all(abs(a - b) <= 24 for a, b in zip(back, wide)), ("back", back, wide)
            pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'chrom'); p.el.style.height = p.h + 90 + 'px'; })()"); hold(pg, 300); mine = pg.evaluate(hs); assert mine[0] > back[0] + 60, mine      # what the resize corner does
            pg.set_viewport_size({"width": 820, "height": 1180}); hold(pg, 600); assert pg.evaluate(hs) == mine, "a height set by hand changed"
            pg.context.close()
        step("the starting panels fill the turned page, a height set by hand stays", heights)
        def gcms(w, h):
            pg = page(w, h, "GC-EI.mzML"); hold(pg, 500)
            assert pg.evaluate(FREE, "#sb-toggle"), f"Files is covered at {w} px"
            pg.context.close()
        for w, h in ((768, 1024), (820, 1180)): step(f"a GC-MS file leaves Files free at {w} px", lambda: gcms(w, h))
        step("no page error", lambda: r.errs and (_ for _ in ()).throw(AssertionError(r.errs[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
