# e2e_doppio_clic: double click on a graph: zoomed = whole view (undoable), not zoomed = the main action (cases D of the shortcuts matrix); on an axis: that axis alone goes back
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
r = Run(port=8869, wd="/tmp/wd_doppio")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz(f) for f in FILES])
        pg.wait_for_timeout(1000); pg.click("text=Load data"); ready(pg)
        def dbl(sel, fx=0.5, fy=0.5):
            c = pg.locator(sel + " canvas").first; c.scroll_into_view_if_needed(); b = c.bounding_box()
            pg.mouse.dblclick(b["x"] + b["width"] * fx, b["y"] + b["height"] * fy); pg.wait_for_timeout(900)
        nspec = lambda: pg.evaluate("E.panels.filter(p=>p.type==='spec').length")
        CH = "E.panels.find(p=>p.type==='chrom')"
        def tic():
            open_kind(pg, "full"); ready(pg)
            pg.evaluate(f"{CH}.zoom=[1,2]"); n = nspec()
            dbl(".pnl.chrom")
            assert pg.evaluate(f"{CH}.zoom") is None and nspec() == n, "D1: zoomed double click = whole view, no new spectrum"
            pg.evaluate(f"undoZoom({CH})"); assert pg.evaluate(f"{CH}.zoom") == [1, 2], "D1: the whole view can be undone (pushZh)"
            pg.evaluate(f"{CH}.zoom=null"); dbl(".pnl.chrom")
            assert pg.evaluate(f"{CH}.cur") is not None, "D2: not zoomed = spectrum at that RT (cursor set)"
        step("D1/D2: TIC zoomed = whole view and undo; not zoomed = spectrum at the RT", tic)
        def mrm():
            open_kind(pg, "mrm"); ready(pg)
            M = "E.panels.find(p=>p.type==='mrm')"; n = pg.evaluate("E.panels.length")
            pg.evaluate(f"{M}.zoom=[1,2]"); dbl(".pnl.mrm")
            assert pg.evaluate(f"{M}.zoom") is None; pg.evaluate(f"undoZoom({M})"); assert pg.evaluate(f"{M}.zoom") == [1, 2], "D6: undoable"
            pg.evaluate(f"{M}.zoom=null"); dbl(".pnl.mrm")
            assert pg.evaluate("E.panels.length") == n and pg.evaluate("E.tab") == "mrm", "D7: nothing happens"
        step("D6/D7: MRM zoomed = whole view and undo; not zoomed = nothing", mrm)
        def dblp(P, fx=0.5, fy=0.5):                      # double click on the canvas of that very panel
            pg.evaluate(f"{P}.cv.scrollIntoView({{block:'center'}})"); pg.wait_for_timeout(200)
            b = pg.evaluate(f"(()=>{{const r={P}.cv.getBoundingClientRect();return [r.left,r.top,r.width,r.height]}})()")
            pg.mouse.dblclick(b[0] + b[2] * fx, b[1] + b[3] * fy); pg.wait_for_timeout(900)
        def spec():
            open_kind(pg, "full"); ready(pg)
            S = "E.panels.find(p=>p.type==='spec'&&p.tab==='full')"
            if not pg.evaluate("!!" + S): dbl(".pnl.chrom"); pg.wait_for_timeout(500)
            pg.evaluate(f"(()=>{{const p={S};p.scrollTo&&0;p.zoom=[p._a.x0+10,p._a.x1-10];draw(p)}})()")
            dblp(S)
            assert pg.evaluate(f"{S}.zoom") is None, "D8: zoomed spectrum = whole view"
            pg.evaluate(f"undoZoom({S})"); assert pg.evaluate(f"!!{S}.zoom"), "D8: undoable"
            pg.evaluate(f"(()=>{{const p={S};p.zoom=null;p.meas={{ref:100,list:[]}};draw(p)}})()"); dblp(S, 0.5, 0.2)
            assert pg.evaluate(f"{S}.meas") is None, "D9: not zoomed = takes off the measures"
        step("D8/D9: spectrum zoomed = whole view and undo; not zoomed = measures off", spec)
        def annot():
            open_kind(pg, "full"); ready(pg)
            pg.evaluate(f"(()=>{{const p={CH};p.anns.push({{x:(p._a.x0+p._a.x1)/2,text:'test'}});draw(p)}})()"); pg.wait_for_timeout(300)
            pos = pg.evaluate(f"(()=>{{const p={CH},q=p.cv.getBoundingClientRect(),l=p._a.lbls.find(b=>b.ann);return [q.left+l.x+l.w/2,q.top+l.y+l.h/2]}})()")
            pg.mouse.dblclick(pos[0], pos[1]); pg.wait_for_timeout(400)
            assert "Annotation" in pg.inner_text("#asktxt"), pg.inner_text("#asktxt"); pg.click("#askno")
        step("D15: annotation window with the translated title", annot)
        def mapa():
            open_kind(pg, "full"); ready(pg); pg.click("#np-map"); ready(pg); wait_for_js(pg, "E.panels.some(p=>p.type==='map'&&p._a)")
            MP = "E.panels.find(p=>p.type==='map')"; n = nspec()
            pg.evaluate(f"MAPPA.whole({MP})"); dblp(MP, 0.5, 0.5); wait_for_js(pg, f"E.panels.filter(p=>p.type==='spec').length=={n + 1}")
            assert nspec() == n + 1, "D10: whole map = spectrum at that RT"
            pg.evaluate(f"{MP}.zoom=[{MP}._a.x0+1,{MP}._a.x1-1]"); pg.evaluate(f"draw({MP})"); dblp(MP, 0.5, 0.5)
            assert pg.evaluate(f"{MP}.zoom") is None and nspec() == n + 1, "D11: zoomed map = whole view, no new spectrum"
            pg.evaluate(f"undoZoom({MP})"); assert pg.evaluate(f"!!{MP}.zoom"), "D11: undoable"
        step("D10/D11: map whole = spectrum, zoomed = whole view and undo", mapa)
        # double click / double tap on the numbers of an axis: that axis goes back to the whole range (one undo step), no spectrum opens
        def axdbl(P, ax):                                   # ax "x": the strip under the plot; ax "y": the strip left of it
            pg.evaluate(f"{P}.cv.scrollIntoView({{block:'center'}})"); pg.evaluate("new Promise(r=>requestAnimationFrame(()=>r()))")
            b = pg.evaluate(f"(()=>{{const r={P}.cv.getBoundingClientRect(),a={P}._a;return [r.left,r.top,a.W,a.H,M.l,M.r,M.t,M.b]}})()")
            x, y = (b[0] + b[4] + (b[2] - b[4] - b[5]) / 2, b[1] + b[3] - b[7] / 2) if ax == "x" else (b[0] + b[4] / 2, b[1] + b[6] + (b[3] - b[6] - b[7]) / 2)
            pg.mouse.dblclick(x, y)
        def axes_of(P, zoom_js):
            pg.evaluate(f"(()=>{{const p={P};{zoom_js};draw(p)}})()")
            n = nspec()
            axdbl(P, "x"); assert pg.evaluate(f"{P}.zoom") is None and pg.evaluate(f"!!{P}.zoomY"), "x axis: only x is back"
            pg.evaluate(f"undoZoom({P})"); assert pg.evaluate(f"!!{P}.zoom"), "x axis: undoable"
            axdbl(P, "y"); assert pg.evaluate(f"!!{P}.zoom") and pg.evaluate(f"{P}.zoomY") is None, "y axis: only y is back"
            axdbl(P, "x"); assert pg.evaluate(f"{P}.zoom") is None and pg.evaluate(f"{P}.zoomY") is None
            axdbl(P, "x"); axdbl(P, "y")                    # already whole: nothing opens (no spectrum at that RT)
            assert nspec() == n, "an axis never opens a spectrum"
        def axes_chrom():
            open_kind(pg, "full"); ready(pg)
            axes_of(CH, "p.zoom=[p._a.x0+0.5,p._a.x1-0.5];p.zoomY=[p._a.yfull[0],p._a.yfull[1]/2]")
        step("A1: TIC axes: double click on one axis puts back that axis only; whole = nothing opens", axes_chrom)
        def axes_mrm():
            open_kind(pg, "mrm"); ready(pg); M_ = "E.panels.find(p=>p.type==='mrm')"
            axes_of(M_, "p.zoom=[p._a.x0+0.5,p._a.x1-0.5];p.zoomY=[p._a.yfull[0],p._a.yfull[1]/2]")
        step("A2: MRM axes", axes_mrm)
        def axes_spec():
            open_kind(pg, "full"); ready(pg)
            S = "E.panels.find(p=>p.type==='spec'&&p.tab==='full')"
            if not pg.evaluate("!!" + S): dbl(".pnl.chrom"); wait_for_js(pg, "!!" + S)
            axes_of(S, "p.zoom=[p._a.x0+10,p._a.x1-10];p.zoomY=[p._a.yfull[0],p._a.yfull[1]/2]")
        step("A3: spectrum axes", axes_spec)
        def axes_map():
            open_kind(pg, "full"); ready(pg); pg.click("#np-map"); ready(pg); wait_for_js(pg, "E.panels.some(p=>p.type==='map'&&p._a)")
            MP = "E.panels.find(p=>p.type==='map')"
            axes_of(MP, "p.zoom=[p._a.x0+0.5,p._a.x1-0.5];p.zoomY=[p._a.y0+10,p._a.y1-10]")
        step("A4: map axes (RT = x, m/z = y)", axes_map)
        def axes_map_touch():                               # the map has its own double tap (mappa.js): a tap pair on an axis must do the same as the mouse
            open_kind(pg, "full"); ready(pg); pg.click("#np-map"); ready(pg); wait_for_js(pg, "E.panels.some(p=>p.type==='map'&&p._a)")
            MP = "E.panels.find(p=>p.type==='map')"
            def taps(ax):
                pg.evaluate(f"""(()=>{{const p={MP},cv=p.cv,r=cv.getBoundingClientRect(),a=p._a,
                  x=r.left+({'M.l+(a.W-M.l-M.r)/2' if ax == 'x' else 'M.l/2'}),y=r.top+({'a.H-M.b/2' if ax == 'x' else 'M.t+(a.H-M.t-M.b)/2'});
                  const ev=t=>{{const q=new Touch({{identifier:1,target:cv,clientX:x,clientY:y}});return new TouchEvent(t,{{touches:t==='touchend'?[]:[q],changedTouches:[q],bubbles:true,cancelable:true}})}};
                  for(let i=0;i<2;i++){{cv.dispatchEvent(ev('touchstart'));cv.dispatchEvent(ev('touchend'))}}}})()""")
            pg.evaluate(f"{MP}.cv.scrollIntoView({{block:'center'}})"); pg.evaluate("new Promise(r=>requestAnimationFrame(()=>r()))")
            pg.evaluate(f"(()=>{{const p={MP};p.zoom=[p._a.x0+0.5,p._a.x1-0.5];p.zoomY=[p._a.y0+10,p._a.y1-10];draw(p)}})()")
            n = nspec(); taps("x")
            assert pg.evaluate(f"{MP}.zoom") is None and pg.evaluate(f"!!{MP}.zoomY"), "map double tap on the x axis: only RT is back"
            taps("y"); assert pg.evaluate(f"{MP}.zoomY") is None, "map double tap on the y axis: m/z is back"
            taps("x"); taps("y"); assert nspec() == n, "an axis double tap never opens a spectrum"
        step("A5: map axes by touch (double tap)", axes_map_touch)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
