"""Pointer moves over the charts stay cheap: one small write inside a panel restyles its neighbourhood and not the whole panel, a move over a chromatogram
costs the same few style recalculations and layouts with one chart or with five (every place is read before the first write), and the two dialogs whose
sections are grids carry the class that makes them so. Counts from Chromium (trace and Performance.getMetrics), not times. Synthetic Full Scan.
Run from the repo root: python3 tests_e2e/e2e_hover_restyle.py"""
# covers: mzlab/web/grafici.js, mzlab/web/guida.js, mzlab/web/scroll.js, mzlab/web/peak-info.js, mzlab/web/integra-parametri.js, mzlab/web/integra-base.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
import dati_sintetici as ds
step = steps = Steps()
D = HERE / "shots" / "hover_restyle_tmp"; D.mkdir(parents=True, exist_ok=True)
F = D / "B_FullMass-t30.mzML"
ds.full_scan(F, 30, np.random.default_rng(2026))
CH = "E.panels.find(q => q.type === 'chrom' && q.el)"
WRITES, MOVES = 20, 20
MAX_ELEMENTS = 20      # 5 measured; the whole panel (68 here) when a `:has()` rule ends on a subject that names nothing
MAX_RECALCS, MAX_LAYOUTS = 6, 5      # per move: 3.2 and 2.2 measured, whatever the number of charts; 13 and 11 with five charts when each chart is read after a write

r = Run(port=9153, wd="/tmp/wd_hover_restyle")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1400, "height": 900})
        pg.set_input_files("#pick", [str(F)])
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=90000); pg.click("text=Load data"); ready(pg)
        wait_for_js(pg, f"E.files.length >= 1 && !!{CH} && !!{CH}._a", timeout=120000)
        cdp = pg.context.new_cdp_session(pg); cdp.send("Performance.enable")
        def counts(): m = {x["name"]: x["value"] for x in cdp.send("Performance.getMetrics")["metrics"]}; return m["RecalcStyleCount"], m["LayoutCount"]
        def centre():
            pg.evaluate(f"{CH}.el.scrollIntoView({{block: 'center'}})"); frames(pg, 3)
            return pg.evaluate(f"(() => {{ const r = {CH}.cv.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; }})()")

        def one_write():
            """The readout of a chart is written and the page is asked for a place straight away: the forced style recalculation must touch a handful of elements."""
            x, y, w, h = centre(); pg.mouse.move(x + w * 0.5, y + h * 0.5); frames(pg, 3)
            bc = r.b.new_browser_cdp_session(); ev, done = [], []
            bc.on("Tracing.dataCollected", lambda e: ev.extend(e["value"])); bc.on("Tracing.tracingComplete", lambda e: done.append(1))
            bc.send("Tracing.start", {"categories": "devtools.timeline,blink.user_timing"})
            pg.evaluate(f"n => {{ const p = {CH}; void document.body.offsetWidth; performance.mark('hr:a'); for (let i = 0; i < n; i++) {{ p.rd.textContent = 'RT ' + (i / 10).toFixed(2) + ' min'; void p.cv.offsetLeft; }} performance.mark('hr:b'); }}", WRITES)
            frames(pg, 2); bc.send("Tracing.end")
            while not done: frames(pg, 1)
            t = {e["name"]: e["ts"] for e in ev if e.get("name") in ("hr:a", "hr:b")}
            assert len(t) == 2, ("marks of the writes not in the trace", sorted(t))
            n = [e.get("args", {}).get("elementCount", 0) for e in ev if e.get("name") == "UpdateLayoutTree" and e.get("ph") == "X" and t["hr:a"] <= e["ts"] <= t["hr:b"]]
            print("  elements restyled by one readout write:", sorted(set(n)), "in", len(n), "recalculations")
            assert len(n) >= WRITES - 1, ("the writes did not force a recalculation each: the probe measures nothing", len(n))
            assert max(n) <= MAX_ELEMENTS, f"one text write in a panel restyles {max(n)} elements (limit {MAX_ELEMENTS})"
        step("one write in a panel restyles its neighbourhood, not the panel", one_write)

        def per_move():
            """Style recalculations and layouts of one pointer move over a chromatogram, each move in its own frame."""
            x, y, w, h = centre(); pg.mouse.move(x + w * 0.3, y + h * 0.4); wait_for_js(pg, "!!window.GUIDA", timeout=30000)      # the guide label script is lazy: loaded by the first hover
            pg.mouse.move(x + w * 0.31, y + h * 0.4); frames(pg, 3)
            a = counts()
            for j in range(MOVES): pg.mouse.move(x + w * (0.35 + 0.5 * j / (MOVES - 1)), y + h * (0.35 + 0.1 * (j % 3))); frames(pg, 1)
            b = counts(); tip = pg.evaluate(f"(!{CH}.tip.hidden || !!document.querySelector('#pbar .pbread')) && !{CH}.vl.hidden")      # one file, one trace: the reading is in the bar
            assert tip, "the pointer is not over the chart: nothing was measured"
            return (b[0] - a[0]) / MOVES, (b[1] - a[1]) / MOVES
        seen = {}
        def moves(k):
            seen[k] = per_move(); print(f"  {k} chromatogram(s): {seen[k][0]:.2f} style recalculations and {seen[k][1]:.2f} layouts per pointer move")
            assert seen[k][0] <= MAX_RECALCS and seen[k][1] <= MAX_LAYOUTS, (k, seen[k], "limits", MAX_RECALCS, MAX_LAYOUTS)
        step("pointer move over the only chromatogram", lambda: moves(1))
        def five():
            for _ in range(4):
                n = pg.evaluate("E.panels.length"); pg.evaluate("document.getElementById('np-chrom').click()")
                wait_for_js(pg, f"E.panels.length > {n} && E.panels.every(q => !q.el || q._a)", timeout=60000); ready(pg)
            k = pg.evaluate("E.panels.filter(q => q.type === 'chrom' && q.el && q.vl).length"); assert k == 5, ("chromatograms open", k)
            moves(5)
            lines = pg.evaluate("E.panels.filter(q => q.type === 'chrom' && q.vl && !q.vl.hidden).length"); assert lines == 5, ("guide lines shown on the linked charts", lines)
            assert seen[5][0] <= seen[1][0] + 1.5 and seen[5][1] <= seen[1][1] + 1.5, ("the cost of a move grows with the number of charts", seen)
        step("pointer move with five chromatograms: same cost", five)

        def grids():
            """Every section of the two dialogs is a grid exactly when it holds label rows, and then it carries the class the stylesheet keys on."""
            sec = "[...document.querySelectorAll('#bigdlg .pk-sec')].map(s => [!!s.querySelector(':scope > .pk-row'), s.classList.contains('pk-rows'), s.hidden ? 'grid' : getComputedStyle(s).display])"      # a section not shown yet has no display to check
            def check(name):
                got = pg.evaluate(sec); assert got and any(g[0] for g in got), (name, "no section with rows", got)
                bad = [g for g in got if g[0] != g[1] or (g[0] and g[2] != "grid")]; assert not bad, (name, "[has rows, has class, display]", got)
            pg.evaluate("Object.assign(PK, PK_DEF); peakParams()"); pg.wait_for_selector("#pk-ok"); check("peak parameters")
            pg.click("#pk-gates-btn"); frames(pg, 2); check("peak parameters with the gates")
            assert pg.evaluate("[...document.querySelectorAll('#bigdlg .pk-sec')].every(s => !s.hidden)"), "the gates section did not open"
            pg.evaluate("document.querySelector('#bigdlg').close()")
            pg.evaluate(f"(() => {{ const p = {CH}, s = p._a.sr[0]; let i = 0; for (let k = 0; k < s.ys.length; k++) if (s.ys[k] > s.ys[i]) i = k; p.ints = []; autoInt(p, s, s.x[i]); draw(p); }})()")
            wait_for_js(pg, f"{CH}.ints.length === 1 && Number.isFinite({CH}.ints[0].area)")
            pg.evaluate(f"(() => {{ const p = {CH}; p.isel = p.ints[0].id; setActive(p); p.cv.focus(); p.cur = p.ints[0].rt; }})()")
            pg.keyboard.press("b"); pg.wait_for_selector("#bigdlg[open] input[name=ib-m]"); check("baseline")
            pg.check("#bigdlg input[name=ib-m][value=line]"); frames(pg, 2); check("baseline, custom line")
        step("dialog sections with rows carry the grid class", grids)
finally:
    r.close()
    import shutil; shutil.rmtree(D, ignore_errors=True)
r.report()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
