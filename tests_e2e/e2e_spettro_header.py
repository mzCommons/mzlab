"""Header of the MS1 spectrum panel (HRMS DDA): at typical widths the controls never overlap (what does not fit goes into «⋯»), the file menu keeps a readable
width, and the active panel is marked by a bar on the left, not by a frame on every side."""
import re, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_spettro_header.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("spettroheader")
r = Run(port=8987, wd="/tmp/wd_spettroheader")
# [class, left, right, text overflow, top, bottom] of every visible control of the header of each spectrum panel, in document order; the header has two rows (title row, then the
# .ctl row, a flex wrapper that is not a control itself), so the wrapper is left out and boxes are compared only when they share a row; the move grip is a glyph-less
# handle laid over the left end of the header on purpose (arrange.js, #3876: the header itself is the drag cue), so it is left out too
BOXES = """() => E.panels.filter(q => q.type === 'spec').map(q => { const hd = q.el.querySelector('.hd');
  const l = [...hd.querySelectorAll(':scope > *, .ctl > *')].filter(e => e.offsetWidth && !e.classList.contains('ctl') && !e.classList.contains('arrange-grip')).map(e => { const b = e.getBoundingClientRect(); return [(e.className.toString() || e.tagName), b.left, b.right, e.scrollWidth - e.clientWidth, b.top, b.bottom]; });
  return { l, over: hd.scrollWidth - hd.clientWidth }; })"""
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        wait_for_js(pg, "E.panels.some(q => q.type === 'spec' && q.link != null)")
        def bad(w):
            """The first problem found at this width, or None (the second pass of fitHd runs 300 ms after the resize: the caller retries)."""
            for h in pg.evaluate(BOXES):
                if h["over"] > 1: return (w, "header wider than its panel", h["over"])
                for i, a in enumerate(h["l"]):
                    for b in h["l"][i + 1:]:
                        same_row = min(a[5], b[5]) - max(a[4], b[4]) > 1
                        if same_row and a[2] > b[1] + 1 and b[2] > a[1] + 1: return (w, "overlap", a, b)
                # a label never spills out of its box (the title and the file menu cut with «…» on purpose)
                spill = [c for c in h["l"] if c[3] > 1 and c[0] != "SELECT" and "ttl" not in c[0]]
                if spill: return (w, "text spills", spill)
        def no_overlap():
            for w in (1440, 1100, 900):
                pg.set_viewport_size({"width": w, "height": 900}); wait_for_js(pg, f"innerWidth === {w}")
                for _ in range(10):
                    frames(pg, 10); problem = bad(w)
                    if not problem: break
                assert not problem, problem
        step("the controls of the spectrum header do not overlap (1440, 1100, 900 px)", no_overlap)
        def menu():
            pg.set_viewport_size({"width": 1440, "height": 900}); wait_for_js(pg, "innerWidth === 1440"); frames(pg, 8)
            w = pg.evaluate("E.panels.filter(q => q.type === 'spec').flatMap(q => [...q.el.querySelectorAll('.ctl select[data-o=k]')]).map(e => e.getBoundingClientRect().width)")
            one = pg.evaluate("E.panels.filter(q => q.type === 'spec').every(q => q.fol || tabFiles(q.tab || E.tab).length <= 1)")
            assert all(x >= 100 for x in w) and (not w) == one, (w, one)      # one file in the tab, or a spectrum that follows the list: the menu could not act and is not shown (pannelli.js `idle`)
        step("the file menu keeps at least 100 px, and is not shown where it could not act", menu)
        def active():
            pg.evaluate("setActive(E.panels.find(q => q.type === 'spec'))")
            st = pg.evaluate("(() => { const e = document.querySelector('.pnl.act'), c = getComputedStyle(e); return [c.outlineStyle, c.borderLeftWidth, c.borderLeftColor, c.backgroundImage.startsWith('linear-gradient'), c.backgroundSize.split(' ')[0]]; })()")
            # the side bar of the active (or paired) panel is a 3 px background layer under its transparent 1 px left border (app-side-panels.css): the rounded edge of the panel clips it; no frame around the panel
            assert st[0] == "none" and st[1] == "1px" and st[2] == "rgba(0, 0, 0, 0)" and st[3] and st[4] == "3px", st
        step("the active panel has no frame, a bar on the left", active)
finally:
    r.close()
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
