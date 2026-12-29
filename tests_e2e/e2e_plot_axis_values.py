"""The numbers of the plots are the ones of the file: every axis tick is written with its own value at any zoom (chromatogram, spectrum, map, 3D map), the hover reads the file with
4 significant digits, a file that is over has no value under the pointer, the zoomed map reads the cell it draws, and the stacked note names the normalisation in use.
Two synthetic HR files with invented ions, the second one shorter."""
# covers: mzlab/web/picchi.js, mzlab/web/grafici.js, mzlab/web/numeri.js, mzlab/web/mappa.js, mzlab/web/mappa3d.js
import shutil, sys, tempfile
from pathlib import Path
HERE = Path(__file__).resolve().parent; sys.path.insert(0, str(HERE)); sys.path.insert(0, str(HERE.parent / "tools"))
from lib import *
import numpy as np
import dati_sintetici as ds

RT, MZ = 5.0, 300.1234
step = steps = Steps()

tmp = Path(tempfile.mkdtemp(prefix="plotnum_")); rng = np.random.default_rng(5)
ds.hr_series(tmp / "LONG.mzML", rng, [(MZ, RT, .05, 1.2e7), (450.2345, 7.0, .06, 3e6)])
ds.hr_series(tmp / "SHORT.mzML", rng, [(MZ, RT, .05, 5e6)], rt_end=8.0)
# the texts of the last drawing of every canvas
TEXTS = """(()=>{const P=CanvasRenderingContext2D.prototype,f=P.fillText,c=P.clearRect;window.__texts=new WeakMap();
P.clearRect=function(x,y){if(x<=0&&y<=0)window.__texts.set(this.canvas,[]);return c.apply(this,arguments)};
P.fillText=function(t,x,y){const l=window.__texts.get(this.canvas)||[],m=this.getTransform();l.push([String(t),m.a*x+m.c*y+m.e,m.b*x+m.d*y+m.f]);window.__texts.set(this.canvas,l);return f.apply(this,arguments)}})()"""
P = lambda t: f"E.panels.find(q=>q.type==='{t}'&&q.el&&q.tab===E.tab)"
r = Run(port=8968, wd="/tmp/wd_plotnum")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.add_init_script(TEXTS); pg.reload(); ready(pg)
        # this reload can stop a request that is still on its way: a failure of the reload, not of the page
        r.errs[:] = [e for e in r.errs if not (e[0] == "reqfail" and e[2] == "net::ERR_ABORTED")]
        pg.set_input_files("#pick", [str(tmp / "LONG.mzML"), str(tmp / "SHORT.mzML")]); loaded(pg); open_first(pg); ready(pg)
        def redraw(t, js):
            pg.evaluate(f"(async()=>{{const p={P(t)};{js};await draw(p)}})()"); ready(pg)
        def ticks(t):
            """[(label, value at its place)] of the x and of the y axis of a panel."""
            return pg.evaluate("""([])=>{const p=%s,a=p._a,s=p.cv.width/p.cv.clientWidth,l=window.__texts.get(p.cv).map(q=>[q[0],q[1]/s,q[2]/s]).filter(q=>isFinite(+q[0]));
              const inv=(f,px,lo,hi)=>lo+(px-f(lo))/(f(hi)-f(lo))*(hi-lo),y0=a.map?a.y0:a.ymin,y1=a.map?a.y1:a.ymax;
              return {x:l.filter(q=>q[2]>a.H-M.b+4&&q[2]<a.H-M.b+22).map(q=>[q[0],inv(a.X,q[1],a.x0,a.x1)]),y:l.filter(q=>q[1]<M.l&&q[2]<a.H-M.b+8).map(q=>[q[0],inv(a.Y,q[2]-3.5*fz(),y0,y1)]),sx:a.x1-a.x0,sy:y1-y0}}""" % P(t), [])
        def true_ticks(t, axis):
            k = ticks(t); lab = k[axis]; span = k["s" + axis]
            assert len(lab) >= 3 and len({l for l, _ in lab}) == len(lab), (t, axis, lab)
            bad = [(l, v) for i, (l, v) in enumerate(lab) if abs(float(l) - v) > span * (0.02 if axis == "x" and i == len(lab) - 1 else 0.004)];      # the last number of the x axis can sit a few pixels to the left, to stay inside the canvas
            assert not bad, (t, axis, bad)
        def chrom_axes():
            true_ticks("chrom", "x"); true_ticks("chrom", "y")
            redraw("chrom", "p.zoom=[4.95,5.03];p.zoomY=[1.00e7,1.05e7]"); true_ticks("chrom", "x"); true_ticks("chrom", "y")
            redraw("chrom", "p.zoom=null;p.zoomY=null")
        step("chromatogram: every tick is its own value, zoomed in too", chrom_axes)
        def between():
            redraw("chrom", "const x=p._a.sr[0].x,i=x.findIndex(t=>t>5);p.zoom=[x[i-1]+.008,x[i]-.008]")
            a = pg.evaluate(f"(p=>{{const s=p._a.sr[0],i=s.x.findIndex(t=>t>p._a.x0);return [s.x[i]>p._a.x1,Math.min(s.y[i-1],s.y[i]),Math.max(s.y[i-1],s.y[i]),p._a.ymax]}})({P('chrom')})")
            assert a[0] and a[1] < a[3] < a[2] * 1.5, a
            cols = pg.evaluate(f"(p=>{{const c=p.cv,s=c.width/c.clientWidth,a=p._a,g=c.getContext('2d'),y=Math.round(a.H-M.b-4);return [.02,.5,.98].map(f=>g.getImageData(Math.round((M.l+f*(a.W-M.l-M.r))*s),M.t*s,1,(y-M.t)*s).data.filter((v,i)=>i%4===3&&v>60).length)}})({P('chrom')})")
            assert all(cols), ("the line crosses the whole plot", cols)
            redraw("chrom", "p.zoom=null")
        step("chromatogram: a zoom between two scans keeps the line in the plot", between)
        def spec_axis():
            redraw("spec", "p.zoom=[300.1,300.2]")
            cut = pg.evaluate("p=>{const s=p.cv.width/p.cv.clientWidth,g=p.cv.getContext('2d');return window.__texts.get(p.cv).filter(q=>q[2]/s>p._a.H-M.b+4&&q[2]/s<p._a.H-M.b+22&&q[1]/s+g.measureText(q[0]).width/2>p.cv.clientWidth)}".replace("p=>", f"(p=>", 1) + f")({P('spec')})")
            assert not cut, ("a tick label leaves the canvas", cut)
            redraw("spec", "p.zoom=[300.12,300.16]"); true_ticks("spec", "x"); redraw("spec", "p.zoom=null")
        step("spectrum: m/z ticks of a narrow zoom", spec_axis)
        def hover():
            pg.evaluate("(async()=>{E.browse=false;E.files.forEach(f=>f.vis=true);for(const q of E.panels)await draw(q)})()"); ready(pg)
            got = pg.evaluate(f"(p=>{{const s=p._a.sr[0],i=s.y.indexOf(Math.max(...s.y));return [p._a.sr.length,p._a.hov(p._a.X(s.x[i]),60).html,s.y[i].toExponential(3),p._a.hov(p._a.X(10),60).html]}})({P('chrom')})")
            assert got[0] == 2 and "<div" not in got[1] and got[2] not in got[1] and "10.00 min" in got[3], got      # two files ticked: the box holds the time alone
            # the value is the reading of the panel bar, one file at a time
            one = pg.evaluate("""([])=>(async()=>{const p=%s,out={},all=E.files.filter(f=>!f.gone);for(const f of all){all.forEach(g=>{g.vis=g===f});await draw(p);const a=p._a,s=a.sr[0],i=s.y.indexOf(Math.max(...s.y));
              out[f.label]=[a.sr.length,a.hov(a.X(s.x[i]),60).bar.v,s.y[i].toExponential(3),a.hov(a.X(10),60).bar.v,s.x[s.x.length-1]]}all.forEach(f=>{f.vis=true});await draw(p);return out})()""" % P("chrom"), []); ready(pg)
            assert len(one) == 2, one
            for name, (n, top, want, late, end) in one.items():
                assert n == 1 and top == want, (name, one)
                assert (late == "–") == ("SHORT" in name), (name, "no value after the end of the file", one)
        step("hover: 4 digits of the file, no value after the end of a file", hover)
        def peak_box():
            html, y = pg.evaluate(f"(p=>{{const d=p._a.data[0].d,v=d.y0||d.y,i=v.indexOf(Math.max(...v));return [p._a.hov(p._a.X(d.mz[i]),60).html,v[i].toExponential(3)]}})({P('spec')})")
            assert y in html, (y, html)
            redraw("spec", "p.rel=true"); html = pg.evaluate(f"(p=>p._a.hov(p._a.X(p._a.data[0].d.mz[p._a.data[0].d.y.indexOf(Math.max(...p._a.data[0].d.y))]),60).html)({P('spec')})")
            assert y in html and "%" in html, (y, html); redraw("spec", "p.rel=false")
        step("spectrum: the box of a peak has 4 digits, percent axis too", peak_box)
        def note():
            leg = f"(p=>(p.corrbar||p.leg).textContent)({P('chrom')})"
            redraw("chrom", "p.mode='stk';p.norm100=true"); assert "its own maximum" in pg.evaluate(leg), pg.evaluate(leg)
            redraw("chrom", "p.norm100=false"); assert "common scale" in pg.evaluate(leg), pg.evaluate(leg)
            redraw("chrom", "p.mode='ovl'")
        step("stacked view: the note says which scale the rows have", note)
        def map2d():
            pg.evaluate("document.querySelector('#np-map').click()"); wait_for_js(pg, P("map") + "?._a"); ready(pg)
            redraw("map", "p.zoom=[4.7,5.7];p.zoomY=[298,302]"); true_ticks("map", "y")
            redraw("map", "p.zoomY=[300.05,300.25]"); true_ticks("map", "y"); true_ticks("map", "x")
            wait_for_js(pg, P("map") + "._mz.reg && " + P("map") + "._mz.reg.dmz < 0.01"); ready(pg)
            h = pg.evaluate(f"(p=>{{const a=p._a,R=p._mz.reg,m=300.07;return [a.hov(a.X({RT}),a.Y(m)).html,a.mapv({RT},m),MAPPA.valueAt(p,{RT},m)]}})({P('map')})")
            assert h[1] > 1e6 and h[2] < 1e5 and "300-301" not in h[0], h      # the 1 Da cell holds the peak, the drawn one is empty
        step("map: ticks of a zoom, the hover reads the drawn cell", map2d)
        def map3d():
            pg.evaluate("document.querySelector('.pnl.map [data-o=view][data-v=\"3d\"]').click()"); wait_for_js(pg, "!!window.__m3d&&!!window.__m3d.V.Z"); ready(pg)
            for span in ([298, 302], [300.12, 300.13]):
                pg.evaluate("z=>{__m3d.V.mz=z}", span); pg.evaluate("document.querySelector('[data-m=bg]').click()")
                wait_for_js(pg, f"Math.abs(__m3d.mzAt(0)-{span[0]})<{(span[1] - span[0]) / 5}"); ready(pg)
                pg.evaluate("__m3d.frame()"); t = [q[0] for q in pg.evaluate("window.__texts.get(document.querySelector('.m3d-ov'))")]
                z = [v for v in t[t.index("RT (min)") + 1:t.index("m/z")]]
                assert len(z) >= 3 and len(set(z)) == len(z), z
                d = np.diff([float(v) for v in z]); assert np.allclose(d, d[0], rtol=1e-3), z
        step("3D map: m/z ticks do not repeat", map3d)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
for s_ in steps: print(s_)
errs = [e for e in r.errs if e[0] != "console.warning"]; print("ERRORS", errs[:5])
sys.exit(1 if len(steps) != 8 or [s_ for s_ in steps if s_[1] != "ok"] or errs else 0)
