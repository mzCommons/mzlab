"""Plotting style of the spectrum (SPEC-STYLE-PICK): automatic stays the default; sticks, line and shaded line can be picked per panel, also for
centroid data; reachable from the parameters popover and kept in the panel state. The m/z labels stay inside the plot, also for a peak at its edge."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_spettro_stile.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
r = Run(port=8984, wd="/tmp/wd_stile")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0")])
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("window.__fills=[]; const f=CanvasRenderingContext2D.prototype.fill; CanvasRenderingContext2D.prototype.fill=function(){window.__fills.push(this.globalAlpha); return f.apply(this,arguments)}; 0")
        SP = "E.panels.find(p=>p.type==='spec')"
        redraw = f"(async()=>{{window.__fills=[]; await draw({SP}); return window.__fills.filter(a=>a>0.05&&a<0.5)}})()"
        def default():
            wait_for_js(pg, f"{SP} && {SP}._a")
            assert not pg.evaluate(f"{SP}.sty||null"), "automatic by default"
            n = pg.evaluate(redraw); assert not n, ("centroids: no shading by default", n)
        step("default is automatic: bars, no shading", default)
        def popover():
            bar(pg, ".pnl.spec", "par"); wait_for_js(pg, f"!!{SP}.el.querySelector('.sp-pop [data-s=sty]')")
            assert pg.evaluate(f"[...{SP}.el.querySelectorAll('.sp-pop [data-s=sty] option')].map(o=>o.value).join()") == "auto,stick,line,fill"
            pg.select_option(".pnl.spec .sp-pop [data-s=sty]", "fill")
            wait_for_js(pg, f"{SP}.sty==='fill'")
            n = pg.evaluate(redraw); assert n, "shaded line fills under the peaks, also for centroids"
        step("popover: Shaded line shades a centroid spectrum", popover)
        def line():
            pg.select_option(".pnl.spec .sp-pop [data-s=sty]", "line"); wait_for_js(pg, f"{SP}.sty==='line'")
            assert not pg.evaluate(redraw), "line has no fill"
        step("Line: no shading", line)
        def stick():
            pg.select_option(".pnl.spec .sp-pop [data-s=sty]", "stick"); wait_for_js(pg, f"{SP}.sty==='stick'")
            assert not pg.evaluate(redraw)
        step("Sticks", stick)
        def save():
            pg.select_option(".pnl.spec .sp-pop [data-s=sty]", "fill"); wait_for_js(pg, f"{SP}.sty==='fill'")
            pg.evaluate("uiSave(true)"); wait_for_js(pg, "JSON.stringify(NB.ui||{}).includes('\"sty\":\"fill\"')")
        step("the session keeps the style", save)
        def back():
            pg.select_option(".pnl.spec .sp-pop [data-s=sty]", "auto"); wait_for_js(pg, f"!{SP}.sty")
            assert not pg.evaluate(redraw)
        step("automatic again", back)
        def edges():
            # the tallest labelled peak at the left edge, then at the right edge: its text must not cover the numbers of the axis nor be cut
            m = pg.evaluate(f"{SP}._a.lbls.filter(l => l.m).sort((a, b) => a.y - b.y)[0].m")
            for a, b in ((0.2, 60), (60, 0.2)):
                pg.evaluate(f"(async()=>{{const p={SP}; p.zoom=[{m}-{a}, {m}+{b}]; await draw(p)}})()"); frames(pg, 3)
                x, w, px, lo, hi = pg.evaluate(f"(() => {{ const A = {SP}._a, l = A.lbls.find(l => Math.abs(l.m - {m}) < 1e-6); return [l.x, l.w, A.X({m}), A.X(A.x0), A.X(A.x1)]; }})()")
                assert lo - 2 <= x and x + w <= hi + 2 and min(px - lo, hi - px) < w / 2, ("label", x, x + w, "peak", px, "plot", lo, hi)
                assert pg.evaluate(f"import('/static/figure-scene.js').then(S => !!S.captureSpectrum({SP}))"), ("the figure of this view has no SVG", a, b)
            pg.evaluate(f"(async()=>{{const p={SP}; p.zoom=null; await draw(p)}})()")
        step("the label of a peak at the edge stays inside the plot", edges)
        step("state is coherent", lambda: pg.evaluate("STATO.verifica()") == [] or (_ for _ in ()).throw(AssertionError("stato")))
    errs = [e for e in r.errs if not (e[0].startswith("console") and ("GL" in str(e[1]) or "sandbox" in str(e[1])))]
    steps.append(("no browser errors", "ok" if not errs else "FAIL " + str(errs[:3])))
finally:
    r.close()
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
