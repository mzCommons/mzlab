"""Sight of the RT x m/z map (mirino.js + mappa.js), low and high resolution: the pointer moves fast and the page asks the engine little and only for
what the point needs (one request at a time, the newest point wins), a preview is drawn at once and the exact spectrum / XIC replace it, no exact
data of another point is ever drawn, a scan already visited is not asked again, and the final answer is the same as /api/nearest_scan + /api/spectrum + /api/xic."""
# covers: mzlab/web/mappa-render.js, mzlab/web/mappa-margini.js, mzlab/web/mappa.js, mzlab/web/mirino.js, mzlab/web/xic-lente-disegno.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, hr_variants
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_mappa_mirino.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
COUNT = ("(()=>{window.__rq=[];window.__fl=0;window.__flMax=0;const f=window.fetch;window.fetch=function(u,...a){const m=/api\\/([a-z_]+)/.exec(String(u));"
         "if(!m)return f.call(this,u,...a);window.__rq.push(m[1]);window.__fl++;window.__flMax=Math.max(window.__flMax,window.__fl);"
         "const d=()=>{window.__fl--};return f.call(this,u,...a).then(x=>{d();return x},e=>{d();throw e})}})()")
M = "E.panels.find(q=>q.type==='map')"
r = Run(port=8899, wd="/tmp/wd_mirino_e2e")
def edge_label(pg, c, y0):
    # #5271: a candidate whose apex lies outside the view prints no apex label (the tint still draws); one inside prints it
    pg.evaluate("""(()=>{window.__al=[];if(!XICDRAW.__o)XICDRAW.__o=XICDRAW.apexLabel;XICDRAW.apexLabel=function(g,rt){__al.push(rt);return XICDRAW.__o.apply(this,arguments)};
      if(!XICCANDS.__l)XICCANDS.__l=XICCANDS.labelled;window.__pk=null;XICCANDS.labelled=()=>__pk})()""")
    def move(apex):
        pg.evaluate("window.__al.length=0; window.__pk=%s" % apex)
        pg.mouse.move(c[0] + c[2] * .3, y0); ready(pg); pg.mouse.move(c[0] + c[2] * .62, y0 + 9); frames(pg, 3); ready(pg); frames(pg, 2)
    move("{apex: -50}"); assert pg.evaluate("__al.length") == 0, ("label for an apex left of the view", pg.evaluate("__al"))
    move("{apex: 1e6}"); assert pg.evaluate("__al.length") == 0, ("label for an apex right of the view", pg.evaluate("__al"))
    xr = pg.evaluate(f"(()=>{{const t={M}._mz.xic.tr[0];return [t.rt[0], t.rt[t.rt.length-1]]}})()")
    move("{apex: %r}" % ((xr[0] + xr[1]) / 2)); assert pg.evaluate("__al.length") >= 1, "no label for an apex inside the view"
    pg.evaluate("window.__pk=undefined; XICCANDS.labelled=(...a)=>__pk===undefined?XICCANDS.__l(...a):__pk")

def case(pg, label):
    box = lambda: pg.evaluate(f"(()=>{{const c={M}.cv.getBoundingClientRect();return [c.left,c.top,c.width,c.height]}})()")
    def prepare():
        pg.evaluate(M + ".cv.focus()"); pg.keyboard.press("f"); wait_for_js(pg, M + ".el.classList.contains('max')"); ready(pg)
        pg.evaluate(COUNT)
    step(f"{label}: full screen, sight on", prepare)
    def bitmaps():                                          # the margin plots are never stretched: bitmap aspect = box aspect (1 px)
        for k in ("sp", "xc"):
            w, h, cw, ch = pg.evaluate(f"(()=>{{const c={M}._mz.{k};return [c.width,c.height,c.clientWidth,c.clientHeight]}})()")
            assert cw > 0 and ch > 0, (k, cw, ch)
            assert abs(w / cw - h / ch) * min(cw, ch) <= 1.5, (k, w, h, cw, ch)
    step(f"{label}: margin plots bitmap matches their box", bitmaps)
    c = box(); y0 = c[1] + c[3] * .5
    def sweep():
        pg.evaluate("window.__rq.length=0; window.__flMax=0")
        pg.mouse.move(c[0] + c[2] * .2, y0)
        samples = []
        for i in range(70):                                     # fast: no pause between events
            pg.mouse.move(c[0] + c[2] * .2 + i * 7, y0 + (i % 7) * 4)
            if i % 5 == 0: samples.append(pg.evaluate(f"(()=>{{const s={M}._mz.shown;return s?{{sp:s.sp,xi:s.xi,rt:s.pt.rt,mz:s.pt.mz}}:null}})()"))
        ready(pg); wait_for_js(pg, "(s => !!s && !!s.sp && !!s.xi)(" + M + "._mz.shown)")
        rq = pg.evaluate("window.__rq"); n = len(rq)
        assert "nearest_scan" not in rq and "spectrum" not in rq, rq                          # the scan is found in the page, one scan by position
        assert n <= 70 + 8, n                                                                 # at most about one request per event, never a queue per pixel
        assert pg.evaluate("window.__flMax") <= 2, pg.evaluate("window.__flMax")              # spectrum + XIC of one point; the newest wins
        k = pg.evaluate(M + "._a.f.k"); lv = pg.evaluate(M + "._a.f.lv||1")
        axis = pg.evaluate(f"fetch('api/scan_axis?k={k}&level={lv}').then(r=>r.json())")
        near = lambda rt: min(range(len(axis["rt"])), key=lambda i: abs(axis["rt"][i] - rt))
        for s in samples:
            if s and s["sp"]: assert s["sp"].endswith("|%d" % axis["sid"][near(s["rt"])]), (s, "exact spectrum of another point")      # never a stale exact answer
        # the final state: exact spectrum and XIC of the final point
        sh = pg.evaluate(f"{M}._mz.shown"); assert sh["sp"] and sh["xi"], sh
        pt = sh["pt"]; i = near(pt["rt"]); assert sh["sp"].endswith("|%d" % axis["sid"][i]), (sh, axis["sid"][i])
        return rq
    step(f"{label}: 70 fast events: few requests, one at a time, newest wins, no stale exact data", sweep)
    def same():
        sh = pg.evaluate(f"({M}._mz.shown)"); pt = sh["pt"]
        n = pg.evaluate(f"fetch('api/nearest_scan?k={pg.evaluate(M + '._a.f.k')}&rt=' + {pt['rt']!r} + '&level={pg.evaluate(M + '._a.f.lv||1')}').then(r=>r.json())")
        old = pg.evaluate(f"fetch('api/spectrum?k={pg.evaluate(M + '._a.f.k')}&rt0=' + ({n['rt']} - 1e-4) + '&rt1=' + ({n['rt']} + 1e-4) + '&level={pg.evaluate(M + '._a.f.lv||1')}&bin=0.1' + MERGE()).then(r=>r.json())")
        sp = pg.evaluate(f"{M}._mz.spec"); assert sp["sid"] == n["sid"] and sp["mz"] == old["mz"] and sp["y"] == old["y"], (sp["sid"], n)
        xi = pg.evaluate(f"{M}._mz.xic"); k = pg.evaluate(M + "._a.f.k")
        ox = pg.evaluate(f"fetch('api/xic?k={k}&mz=' + {xi['c']!r} + '&tol=' + {xi['tol']!r} + '&level={pg.evaluate(M + '._a.f.lv||1')}').then(r=>r.json())")
        assert xi["tr"] == ox["traces"], "XIC differs from /api/xic"
    step(f"{label}: the final spectrum and XIC are those of nearest_scan + spectrum + xic", same)
    def cands():
        # #4766: the supported peaks of the XIC are asked once per exact trace, never for the preview under the moving pointer (no request per frame)
        pg.evaluate("(()=>{const q=QUALITA;if(!q.__o)q.__o=q.candidates;window.__cq=[];q.candidates=function(rt){__cq.push(rt.length);return q.__o.apply(this,arguments)}})()")
        pg.evaluate("window.__rq.length=0")
        for i in range(40): pg.mouse.move(c[0] + c[2] * (.3 + .01 * i), y0 + (i % 5) * 3)
        ready(pg); wait_for_js(pg, "(s => !!s && !!s.xi)(" + M + "._mz.shown)"); frames(pg, 4)
        n, nx = pg.evaluate("__cq.length"), pg.evaluate("__rq.filter(x=>x==='xic').length")
        assert 1 <= n <= nx + 1, (n, nx)
        pg.mouse.move(c[0] + c[2] * .69, y0 + 12); frames(pg, 2); ready(pg); m = pg.evaluate("__cq.length")
        pg.mouse.move(c[0] + c[2] * .3, y0); ready(pg); pg.mouse.move(c[0] + c[2] * .69, y0 + 12); frames(pg, 2); ready(pg)
        assert pg.evaluate("__cq.length") <= m + 1, ("the same XIC was judged again", m, pg.evaluate("__cq.length"))
    step(f"{label}: candidates of the map XIC asked once per exact trace, never per preview frame", cands)
    step(f"{label}: no apex label for a candidate whose apex is outside the view of the map XIC", lambda: edge_label(pg, c, y0))
    def preview():
        pg.evaluate("window.__seen=false;setInterval(()=>{const s=" + M + "._mz.shown;if(s&&(!s.sp||!s.xi))window.__seen=true},4)")
        pg.mouse.move(c[0] + c[2] * .8, y0 - 60); pg.mouse.move(c[0] + c[2] * .35, y0 + 50); pg.mouse.move(c[0] + c[2] * .65, y0 - 20)
        frames(pg, 3); ready(pg)
        assert pg.evaluate("window.__seen"), "no preview was drawn before the exact answer"
        sh = pg.evaluate(f"{M}._mz.shown"); assert sh["sp"] and sh["xi"], sh                  # and the exact answer replaced it
    step(f"{label}: a preview (from the matrix of the map) first, the exact data replace it", preview)
    def cached():
        # 12 stops, each answered; the same 12 stops again ask nothing for the spectra (they come from the cache of the page)
        pos = [(c[0] + c[2] * (.25 + .04 * i), y0 + (i % 3) * 5) for i in range(12)]
        for q in pos: pg.mouse.move(*q); frames(pg, 3); ready(pg)
        for q in pos: pg.mouse.move(*q); ready(pg)      # the first stop of a pass can read the map before its layout settles: a second lap fills the cache
        pg.evaluate("window.__rq.length=0")
        for q in pos: pg.mouse.move(*q); frames(pg, 3); ready(pg)
        ready(pg)
        rq = pg.evaluate("window.__rq"); assert rq.count("spectra") == 0 and rq.count("xic") == 0, rq
    step(f"{label}: scans visited before come from the cache", cached)
    def keyboard():
        pg.evaluate(M + ".cv.focus()"); p0 = pg.evaluate(f"MAPPA.point({M})")
        pg.keyboard.press("ArrowRight"); pg.keyboard.press("ArrowRight"); ready(pg); wait_for_js(pg, f"MAPPA.point({M}).rt > {p0['rt']!r}")
        p1 = pg.evaluate(f"MAPPA.point({M})"); assert p1["rt"] > p0["rt"]
        sh = pg.evaluate(f"{M}._mz.shown"); assert sh["sp"] and sh["xi"], sh
    step(f"{label}: arrows still move the sight scan by scan", keyboard)
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        pg = b.new_context(locale="en-US", viewport={"width": 1440, "height": 950}).new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "typeof E !== 'undefined'")
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 1")
        pg.click("#opbtn"); ready(pg); pg.click("#np-map"); ready(pg); wait_for_js(pg, M + "._a")
        pg.evaluate(M + ".el.scrollIntoView({block:'center'})")
        case(pg, "LR")
        # high resolution: the Full Scans of a synthetic Orbitrap file, in a session of their own
        D = synth("mirino"); hr = hr_variants(D / "HR_DDA-Exploris-t30.mzML", D)[0]
        pg2 = b.new_context(locale="en-US", viewport={"width": 1440, "height": 950}).new_page()
        pg2.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg2.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        r2 = Run(port=8900, wd="/tmp/wd_mirino_e2e2")
        try:
            pg2.goto(f"http://127.0.0.1:{r2.port}/"); wait_for_js(pg2, "typeof E !== 'undefined'")
            pg2.set_input_files("#pick", [str(hr)]); wait_for_js(pg2, "document.querySelectorAll('#flist input[data-k=use]').length >= 1")
            pg2.click("#opbtn"); ready(pg2); frames(pg2, 3); pg2.evaluate("document.querySelector('.fl')?.click()"); ready(pg2)
            pg2.evaluate("reveal(addPanel('map',{k:E.files[0].k}))"); ready(pg2); wait_for_js(pg2, M + "._a")
            case(pg2, "HR")
        finally:
            r2.close()
        b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
