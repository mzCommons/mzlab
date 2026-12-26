"""Panels arranged at different moments never share a row by chance, and never lie on each other: hidden panels after the other resolution was open, a closed panel after another
one opened, two types of data side by side while the page changes width."""
# covers: mzlab/web/layout.js, mzlab/web/pannelli.js, mzlab/web/hidden-panels.js, mzlab/web/session-away.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, str(e)[:900]))
    print(steps[-1], flush=True)
r = Run(port=9301, wd="/tmp/wd_panel_rows")
ROWS = "LAYOUT.righeDi(stackOrder()).map(l => l.map(q => q.type + ':' + q.tab))"
OVER = """(() => { const l = stackOrder().map(q => [q.type + ':' + q.tab, q.el.getBoundingClientRect()]), out = [];
  l.forEach(([a, x], i) => l.slice(i + 1).forEach(([b, y]) => { if (Math.min(x.right, y.right) - Math.max(x.left, y.left) > 4 && Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top) > 4) out.push(a + ' on ' + b); })); return out; })()"""
CHROM = "E.panels.find(q => q.type === 'chrom' && q.tab === '%s')"
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1440, "height": 1000})
        pg.set_input_files("#pick", [mz(f) for f in ("B_FullMass-t0", "B_MS2-t15", "B_MRM-t0", "HR_DDA-Exploris-t30")])
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 4"); show_table(pg)
        if pg.is_visible("text=Load data"): pg.click("text=Load data")
        ready(pg); wait_for_js(pg, "OPENNOW.busy() === 0")
        def world(hr): pg.evaluate(f"OPENNOW.toWorld({'true' if hr else 'false'})"); wait_for_js(pg, f"OPENNOW.busy() === 0 && OPENNOW.world() === {'true' if hr else 'false'}", 60000); hold(pg, 400); ready(pg)
        def apart(want):
            wait_for_js(pg, f"{ROWS}.flat().length === {len(sum(want, []))}", 15000); frames(pg, 4)
            rows, over = pg.evaluate(ROWS), pg.evaluate(OVER); assert not over, f"{over} in {rows}"; assert sorted(map(sorted, rows)) == sorted(map(sorted, want)), rows
        if pg.evaluate("OPENNOW.world()"): world(False)
        FULL, MS2, MRM = [["chrom:full"], ["spec:full"]], [["chrom:ms2"], ["spec:ms2"]], [["mrm:mrm"]]
        def other_world():
            pg.evaluate("setVisOf(E.files, true)"); ready(pg); apart(FULL + MS2 + MRM)
            for name, kind in (("B_MS2-t15", "ms2"), ("B_MRM-t0", "mrm")):
                pg.evaluate(f"soloFile(E.files.find(f => f.file.startsWith('{name}')))"); ready(pg); world(True); world(False)
                pg.evaluate("setVisOf(E.files, true)"); ready(pg); apart(FULL + MS2 + MRM)
        step("panels hidden before the other resolution was open come back on rows of their own", other_world)
        def undo():
            pg.evaluate("setVisOf(E.files, false); setVisOf(E.files.filter(f => f.kind === 'full'), true)"); ready(pg); apart(FULL)
            pg.evaluate("closePanelWithUndo(E.panels.find(q => q.type === 'spec')); addPanel('chrom', { tab: 'full', kind: 'bpc' }); relayout()"); ready(pg)
            pg.evaluate("HISTORY.undo()"); ready(pg); apart(FULL + [["chrom:full"]])
            pg.evaluate("closePanel(E.panels.find(q => q.kind === 'bpc')); relayout()"); ready(pg)
        step("a closed panel comes back on its own row, not beside the panel opened meanwhile", undo)
        def width():
            pg.evaluate("setVisOf(E.files.filter(f => f.kind !== 'mrm'), true)"); ready(pg)
            pg.evaluate("if (E.panels.some(q => q.tab === 'mrm')) setVisOf(E.files.filter(f => f.kind === 'mrm'), false)"); ready(pg)
            pg.evaluate(f"loadScript('arrange.js').catch(() => 0).then(() => arrRun({CHROM % 'ms2'}, {{ k: 'dx', t: ({CHROM % 'full'}).id, solo: true }}))"); ready(pg)
            want = [["chrom:full", "chrom:ms2"], ["spec:full"], ["spec:ms2"]]; apart(want)
            for w in (1640, 1360, 1440): pg.set_viewport_size({"width": w, "height": 1000}); hold(pg, 400); ready(pg); apart(want)
            pg.evaluate(f"closePanel({CHROM % 'ms2'}); relayout()"); frames(pg, 4); w = pg.evaluate(f"[({CHROM % 'full'}).w, hostWidth()]"); assert abs(w[0] - w[1]) < 3, f"the panel left alone in its row is not as wide as the page: {w}"
        step("two types of data side by side stay so when the page changes width", width)
        def other_width():
            """the window changes while panels wait (hidden with their files, or closed): they come back as wide as the page is now, and go on following it"""
            def wide(n): hold(pg, 300); ready(pg); wait_for_js(pg, f"E.panels.length === {n} && E.panels.every(q => q.full && Math.abs(q.w - hostWidth()) < 3)", 10000)
            pg.evaluate("backToWork()"); pg.wait_for_selector("#dpanels", state="visible")      # the sample table lay over the panels
            pg.evaluate("setVisOf(E.files, true)"); n = 4; wide(n); apart(FULL + [["spec:ms2"]] + MRM)      # two panels hidden at different moments: a row each
            pg.evaluate("setVisOf(E.files.filter(f => f.kind !== 'full'), false)"); wide(2)
            pg.set_viewport_size({"width": 1700, "height": 1000}); wide(2); pg.evaluate("setVisOf(E.files, true)"); wide(n)
            pg.evaluate("closePanelWithUndo(E.panels.find(q => q.type === 'mrm'))"); wide(n - 1)
            pg.set_viewport_size({"width": 1300, "height": 1000}); wide(n - 1); pg.evaluate("HISTORY.undo()"); wide(n)
            pg.set_viewport_size({"width": 1440, "height": 1000}); wide(n)
        step("panels that come back after the window changed are as wide as the page", other_width)
        def beside_reload():
            """two panels put side by side by hand are still so after a reload, also when a panel closed before it opens again: it goes under the row, not in the middle of it"""
            pg.evaluate("loadScript('arrange.js').catch(() => 0).then(() => arrRun(E.panels.find(q => q.type === 'spec' && q.tab === 'full'), { k: 'dx', t: E.panels.find(q => q.type === 'chrom').id, solo: true }))"); ready(pg)
            want = [["chrom:full", "spec:full"], ["spec:ms2"]] + MRM; hold(pg, 400); apart(want)
            for close in ("0", "closePanel(E.panels.find(q => q.type === 'mrm')); relayout()"):
                pg.evaluate(f"{close}; uiSave(true)"); ready(pg); pg.reload(); ready(pg); wait_for_js(pg, "E.panels.length === 4", 60000); hold(pg, 600); ready(pg); apart(want)
                assert pg.evaluate("E.panels.every(q => q.full)"), "a panel of the row is loose on the page"
        step("two panels side by side are still so after a reload", beside_reload)
finally:
    r.close()
bad = [e for e in r.errs if e[0] == "pageerror"]
if bad or any(s[1] != "ok" for s in steps): r.report()
assert len(steps) == 5 and all(s[1] == "ok" for s in steps) and not bad
