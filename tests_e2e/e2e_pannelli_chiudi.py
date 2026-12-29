"""Every panel has its close X inside the panel, also narrow, and the X closes it: chromatogram, Full Scan spectrum, MS2 of a DDA file (with its ‹ i/N › group), MS2 file panels."""
# covers: mzlab/web/pannelli.js, mzlab/web/azioni-barra.js, mzlab/web/dda-naviga.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
ES = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
# the X of every panel: its box lies inside the panel box (a clipped X is outside it), then a real click removes the panel
OUT = """() => E.panels.map(p => { const x = p.el.querySelector('.hd .x'); if (!x) return [p.id, p.type, 'no X']; const a = x.getBoundingClientRect(), b = p.el.getBoundingClientRect();
  return a.width > 0 && a.left >= b.left && a.right <= b.right + 1 ? null : [p.id, p.type, 'X outside the panel by ' + Math.round(a.right - b.right) + ' px'] }).filter(Boolean)"""
STEADY = """(() => { window.__steady = E.panels.some(p => p.el.offsetWidth > %d) || (%s)().length ? 0 : window.__steady + 1; return window.__steady >= 3; })()"""
def narrow_and_close(pg, label):
    for w in (700, 520, 440):   # 440 px: the narrowest a panel is drawn side by side (minW in pannelli.js)
        # The area of the panels gets narrow, not each panel: the layout of a DDA trio (dda.js) gives its panels the width of the area back.
        # A header part that arrives late is fitted on the next frame, so the X must stay inside in three checks in a row.
        pg.evaluate("w => { document.querySelector('#dpanels').style.width = w + 'px'; window.__steady = 0; }", w)
        try: wait_for_js(pg, STEADY % (w, OUT), 5000)
        except Exception:
            raise AssertionError(f"{label} at {w} px: {pg.evaluate(OUT)}, widths {pg.evaluate('E.panels.map(p => p.el.offsetWidth)')}") from None
    # still at 440 px: a longer title (a heavier precursor) is cut with an ellipsis, it never pushes the X out
    pg.evaluate("() => E.panels.forEach(p => { p.el.querySelector('.hd .ttl').append(' with a longer name'); fitHd(p); })")
    bad = pg.evaluate(OUT)
    assert not bad, f"{label} at 440 px with a longer title: {bad}"
    n = pg.evaluate("E.panels.length"); assert n, f"{label}: no panel"
    for _ in range(n):
        i = pg.evaluate("E.panels[E.panels.length - 1].id")   # last first: nothing below it moves under the pointer
        c = pg.evaluate("(id) => { const p = E.panels.find(q => q.id === id); p.el.scrollIntoView({block: 'center'}); const r = p.el.querySelector('.hd .x').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }", i)
        pg.mouse.click(c[0], c[1])
        wait_for_js(pg, f"!E.panels.some(p => p.id === {i})", 5000)
    assert pg.evaluate("E.panels.length") == 0, f"{label}: panels left"
D = synth("hrdda")
r = Run(port=8898, wd="/tmp/wd_chiudi")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
        TRIO = "(()=>{const c=E.panels.find(p=>p.type==='chrom'&&p.tab==='full'),s1=E.panels.find(p=>p.type==='spec'&&p.link===c.id),s2=E.panels.find(p=>p.dda!=null);return {c,s1,s2}})()"
        wait_for_js(pg, "(()=>{try{const t=" + TRIO + ";return !!(t.s2&&t.s1._a&&t.s1._a.lbls)}catch(e){return false}})()", 60000)
        pg.evaluate("(async()=>{const t=" + TRIO + ";const D=await DDA.get(t.s1.k);await DDA.selectMs2(t.s2,D.sid[3])})()")
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid!=null&&!!t.s2._a})()", 30000)
        step("DDA trio: X in view at every width, each click closes its panel", lambda: narrow_and_close(pg, "DDA trio"))
finally:
    r.close()
r2 = Run(port=8899, wd="/tmp/wd_chiudi2")
try:
    with sync_playwright() as p:
        pg = r2.page(p)
        stage(pg, [str(ES / f"MS2-{t}min.mzML") for t in (15, 60)])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("setTab('ms2')"); ready(pg)
        step("MS2 files: X in view at every width, each click closes its panel", lambda: narrow_and_close(pg, "MS2 files"))
finally:
    r2.close()
def undo_fit():
    r3 = Run(port=18998, wd="/tmp/wd_chiudi_fit")
    try:
        with sync_playwright() as pw:
            pg = r3.page(pw, viewport={"width": 1440, "height": 1050})
            load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2)
            wait_for_js(pg, "E.panels.length === 3")
            ready(pg)
            shape = "stackOrder().map(p => [p.type, p.y, p.h, p.el.offsetHeight])"
            before = pg.evaluate(shape)
            assert len(before) == 3
            pg.evaluate("stackOrder().at(-1).el.querySelector('.x').click()")
            ready(pg)
            pair = pg.evaluate(shape)
            assert len(pair) == 2 and pair[0][2] > before[0][2], pair
            pg.evaluate("HISTORY.undo()")
            ready(pg)
            assert pg.evaluate(shape) == before, (before, pg.evaluate(shape))
    finally:
        r3.close()


step("undo a DDA close: automatic heights and row positions return", undo_fit)
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
(r.report() if bad else None)
sys.exit(1 if bad else 0)
