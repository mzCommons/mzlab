"""One click of the automatic integration tool on a high-resolution XIC integrates every peak of the stretch shown (Rust auto_integrate, peakq_auto.rs),
in one undoable step; on a low-resolution XIC the same click still integrates only the peak under the cursor, with the edges of autoEdges. The HR click carries
the guard of the low-resolution click (peakq_auto_click.rs): evidence on each record, refused peaks named with the S/N definition, Alt+click keeps them, and the
page engine (QUALITA.click with hr = [x0, x1]) gives the bytes of `mzlab-cli peak auto --set click=1` with exit 0 / 1."""
# covers: mzlab/web/integra-clic.js, mzlab/web/qualita.js, mzlab/web/peaks-worker.js, crates/mzlab-core/src/peakq_auto_click.rs
import sys, os, json, subprocess; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load
import numpy as np
import dati_sintetici as ds
sys.path.insert(0, str(ROOT / "tests"))
from cargo_util import cli_argv
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_integra_hr.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = HERE / "shots" / "integra_hr_tmp"; D.mkdir(parents=True, exist_ok=True)
HRF, LRF = D / ds.HR_NAMES["exploris"], D / "B_FullMass-t30.mzML"
_g0 = ds._g                       # every ion of the HR file elutes twice: a copy at 60 % 2.5 min later, so one XIC trace holds two peaks
ds._g = lambda rt, c, s, tau=0.04: _g0(rt, c, s, tau) + 0.6 * _g0(rt, c + 2.5, s, tau)
try: ds.hr_dda(HRF, np.random.default_rng(31), "exploris")
finally: ds._g = _g0
ds.full_scan(LRF, 30, np.random.default_rng(2026))
WINS = "(()=>{const p=E.panels.find(q=>q.type==='xic');return p.ints.map(i=>[+i.a.toFixed(3),+i.b.toFixed(3)]).sort((u,v)=>u[0]-v[0])})()"

def xic(pg, mz):
    pg.evaluate("openXic(null)"); pg.wait_for_selector("#xic-mz"); pg.fill("#xic-mz", mz); pg.select_option("#xic-file", index=1); pg.click("#xic-go"); ready(pg)
    wait_for_js(pg, "(()=>{const p=E.panels.find(q=>q.type==='xic');return !!(p&&p._a&&p._a.sr&&p._a.sr.length)})()")

def click_at(pg, rt):
    v = pg.evaluate(f"(()=>{{const p=E.panels.find(q=>q.type==='xic'),r=p.cv.getBoundingClientRect();return {{x:r.left+p._a.X({rt}),y:r.top+r.height*0.5}}}})()")
    pg.mouse.click(v["x"], v["y"])

for kind in ("hr", "lr"):
    r = Run(port=8981 if kind == "hr" else 8982, wd=f"/tmp/wd_integra_{kind}")
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            load(pg, [HRF if kind == "hr" else LRF], 4000, 1)
            if kind == "hr":
                xic(pg, "305.0702")          # 5 ppm: the ion at RT 9.0 and its copy at 11.5
                def all_peaks():
                    assert pg.evaluate("hrTrace(E.panels.find(q=>q.type==='xic')._a.sr[0])")
                    bar(pg, ".pnl.xic", "iauto"); click_at(pg, 10.2)
                    wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.length>=2")
                    w = pg.evaluate(WINS); assert len(w) == 2, w
                    assert w[0][0] < 9.0 < w[0][1] and w[1][0] < 11.5 < w[1][1] and w[0][1] <= w[1][0], w
                step("one click on an empty stretch integrates both peaks of the HR trace", all_peaks)
                def parity():
                    # a new window has no area (the label shows «…») until the engine answers and the panel is drawn again
                    wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.every(i=>Number.isFinite(i.area))")
                    v = pg.evaluate("""(async()=>{const p=E.panels.find(q=>q.type==='xic'),s=p._a.sr[0],a=p._a;
                      const r=await QUALITA.autoIntegrate(s.x,s.y,a.x0,a.x1,{smooth:PK.hrSmooth,snr:PK.hrSn});
                      const it=[...p.ints].sort((u,w)=>u.a-w.a);const z=await Promise.all(it.map(i=>QUALITA.peakArea(s.x,s.y,i.a,i.b,1,[])));
                      return it.map((i,k)=>[i.area,JSON.parse(z[k]).area,!!i.base,i.bm,r[k].area])})()""")
                    for page, zero, has_base, bm, over in v:
                        assert bm == "edges" and has_base and abs(page - over) <= 1e-6 * over, v     # over its own baseline by default: the area of the engine (counts x s)
                        assert over > 0 and over <= zero * (1 + 1e-6), v                              # the engine's own baseline only takes background away (its area is counts x s as well, the default unit)
                step("the area shown is the engine's, over the baseline kept on the record", parity)
                def moved_end():
                    # the engine's line stopped high on the tail: an end moved further out goes down with the trace, a wider window never loses area to a line above it
                    P = "E.panels.find(q=>q.type==='xic')"; L = f"{P}.ints.slice().sort((u,v)=>u.a-v.a)[0]"
                    was = pg.evaluate(f"JSON.stringify({P}.ints)")
                    h = pg.evaluate(f"Math.max(...{P}._a.sr[0].y)")
                    pg.evaluate(f"(i=>{{delete i.zero;i.bm='edges';const s={P}._a.sr[0];i.b=s.x[nearIdx(s.x,9.05)];i.base=[i.a,0,i.b,{h}*0.3]}})({L})"); pg.evaluate(f"draw({P}).then(()=>1)")
                    def measured():      # the area shown is the engine's for the window and the line of now, not the one before
                        w = json.loads(pg.evaluate(f"(i=>{{const s={P}._a.sr[0];return QUALITA.peakArea(s.x,s.y,i.a,i.b,2,i.base)}})({L})"))["area"]; wait_for_js(pg, f"Math.abs({L}.area-({w!r}))<=1e-6*Math.abs({w!r})")
                    measured(); v0 = pg.evaluate(f"(i=>[i.b,i.base,i.area])({L})")
                    pg.evaluate(f"{P}._ep.find(q=>q._it==={L}&&q.dataset.e==='1').focus()"); pg.keyboard.press("Shift+ArrowRight")
                    wait_for_js(pg, f"{L}.b>{v0[0]!r}"); measured(); v = pg.evaluate(f"(i=>[i.b,i.base,i.area])({L})")
                    assert v[1][2] == v[0] and v[1][3] < v0[1][3] and v[2] > v0[2], (v0, v)
                    pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('.icmp')")
                    assert pg.evaluate(f"(i=>[i.b,i.base])({L})") == v0[:2]
                    pg.evaluate(f"{P}.ints=JSON.parse({was!r})"); pg.evaluate(f"draw({P}).then(()=>1)")
                step("an end of the engine's line moved out goes down with the trace, Esc gives it back", moved_end)
                def undo_redo():
                    pg.evaluate("HISTORY.undo()"); wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.length===0")
                    click_at(pg, 10.2); wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.length===2")
                    click_at(pg, 10.2); wait_for_js(pg, "!document.querySelector('#qnote').hidden")
                    assert pg.evaluate("E.panels.find(q=>q.type==='xic').ints.length") == 2          # a second click adds nothing over the peaks already integrated
                step("one undo removes all of them; a second click adds no overlapping window", undo_redo)
                def zoomed():
                    pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic');p.ints=[];zoomTo(p,8,10.5)})()"); wait_for_js(pg, "Math.abs(E.panels.find(q=>q.type==='xic')._a.x1-10.5)<0.3")
                    click_at(pg, 9.5); wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.length>=1")
                    w = pg.evaluate(WINS); assert len(w) == 1 and w[0][0] < 9.0 < w[0][1], w
                step("zoomed in, only the peaks of the stretch shown", zoomed)
                NOTE = "(()=>{const n=document.querySelector('#qnote');return n&&!n.hidden?n.textContent:''})()"
                def guard():
                    pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic');p.ints=[];zoomTo(p,0,20)})()"); wait_for_js(pg, "E.panels.find(q=>q.type==='xic')._a.x1>15")
                    click_at(pg, 10.2); wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.length===2")
                    ev = pg.evaluate("E.panels.find(q=>q.type==='xic').ints.map(i=>i.click)")
                    # the synthetic XIC is zero between its peaks: no measurable noise, so sn is null and never a reason (peakq_auto_click.rs)
                    assert all(c and c["points"] >= 5 and (c["sn"] is None if c["noise"] == 0 else c["sn"] >= 3) and c["area"] > 0 and c["refused"] == [] and not c["forced"] for c in ev), ev
                    assert all(c["params"]["min_points"] == 5 and c["params"]["min_sn"] == 3 for c in ev), ev
                    pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic');p.ints=[];PK.minPts=400;draw(p)})()")
                    click_at(pg, 10.2); wait_for_js(pg, NOTE + ".includes('not integrated')")
                    t = pg.evaluate(NOTE)
                    assert pg.evaluate("E.panels.find(q=>q.type==='xic').ints.length") == 0 and "least 400" in t and "noise of the whole trace" in t, t
                    pg.keyboard.down("Alt"); click_at(pg, 10.2); pg.keyboard.up("Alt")
                    wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.length===2")
                    ev = pg.evaluate("E.panels.find(q=>q.type==='xic').ints.map(i=>i.click)")
                    assert all(c["forced"] and "points" in c["refused"] for c in ev), ev
                    pg.evaluate("Object.assign(PK, PK_DEF)")
                step("HR guard: evidence on each record, a refusal names its reasons and the S/N basis, Alt+click keeps them", guard)
                def cli_parity():
                    for pts in (5, 400):
                        pg.evaluate(f"""(async()=>{{const p=E.panels.find(q=>q.type==='xic'),s=p._a.sr[0],a=p._a;window.__w=[a.x0,a.x1];
                          window.__csv='rt,y\\n'+s.x.map((t,k)=>t+','+s.y[k]).join('\\n');window.__c=await QUALITA.click(s.x,s.y,0,false,{{...PK,minPts:{pts}}},false,[a.x0,a.x1])}})()""")
                        wait_for_js(pg, "typeof window.__c==='string'")
                        site, csv, (x0, x1) = pg.evaluate("window.__c"), pg.evaluate("window.__csv"), pg.evaluate("window.__w")
                        argv = cli_argv("peak", "auto", "-", "--from", repr(x0), "--to", repr(x1), "--set", "click=1", "--set", f"min_points={pts}")
                        out = subprocess.run(argv, input=csv, capture_output=True, text=True, cwd=ROOT)
                        ok = json.loads(site)["ok"]
                        assert ok == (pts == 5), site[:300]
                        assert out.stdout == site + "\n" if ok else (json.loads(out.stdout)["code"] == 1 and site in out.stdout), (out.returncode, out.stderr[-300:], out.stdout[:300], site[:300])
                        assert out.returncode == (0 if ok else 1), (out.returncode, out.stderr[:200])
                        pg.evaluate("window.__c=null")
                step("the page engine and mzlab-cli peak auto --set click=1 give the same bytes and the exit codes 0 / 1", cli_parity)
                def params():
                    pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic');p.ints=[];zoomTo(p,0,20);PK.hrSmooth=7;PK.hrSn=9;const f=QUALITA.click;window.__ai=null;QUALITA.click=(...a)=>{if(a[6]){window.__ai={smooth:a[4].hrSmooth,snr:a[4].hrSn};QUALITA.click=f}return f.apply(QUALITA,a)}})()")
                    wait_for_js(pg, "E.panels.find(q=>q.type==='xic')._a.x1>15")
                    click_at(pg, 10.2); wait_for_js(pg, "window.__ai!==null")
                    assert pg.evaluate("window.__ai") == {"smooth": 7, "snr": 9}, pg.evaluate("window.__ai")   # the two settings of the dialog, nothing else
                    pg.evaluate("Object.assign(PK, PK_DEF)")
                step("the HR settings of the dialog reach the engine", params)
                def many():
                    # sixty windows on one trace: the cost of a drawing that grows with the square of their number froze the page on long runs
                    pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic'),s=p._a.sr[0];p.ints=[];p.isel=null;for(let i=0;i<60;i++)addInt(p,s,1+i*0.3,1.25+i*0.3,false);p.isel=null;draw(p)})()")
                    wait_for_js(pg, "(()=>{const p=E.panels.find(q=>q.type==='xic');return (p._bh||[]).length===120&&(p._ep||[]).length===120&&p.ints.every(i=>Number.isFinite(i.area))&&document.querySelectorAll('#manint-x tbody tr').length===60})()")
                    v = pg.evaluate("""(()=>{const p=E.panels.find(q=>q.type==='xic'),L=p._a.lbls.filter(l=>l.int),out={};
                      const d=Object.getOwnPropertyDescriptor(HTMLElement.prototype,'offsetLeft');let n=0;
                      Object.defineProperty(p.cv,'offsetLeft',{configurable:true,get(){n++;return d.get.call(this)}});
                      const at=()=>[...p._bh,...p._ep].map(b=>b.style.left+b.style.top+b.hidden).join(), was=at();
                      BARRE.sync(p); out.reads=n; delete p.cv.offsetLeft; out.same=at()===was;
                      const rows=MANINT.rows;let c=0;MANINT.rows=(...a)=>{c++;return rows(...a)};
                      const tbl=document.querySelector('#manint-x').outerHTML;out.table=MANTR.html().length>0&&tbl.length>0;out.parses=c;MANINT.rows=rows;
                      out.labels=L.length;out.inside=L.every(l=>l.y>=M.t-1&&l.y+l.h<=p._a.H-M.b+1);
                      out.apart=L.every((a,i)=>L.every((b,j)=>i>=j||a.x+a.w<=b.x||b.x+b.w<=a.x||a.y+a.h<=b.y||b.y+b.h<=a.y));return out})()""")
                    assert v["reads"] <= 4 and v["same"], v          # the canvas position is read once per kind of handle, not once per handle
                    assert v["parses"] <= 1 and v["table"], v
                    assert 0 < v["labels"] <= 60 and v["inside"] and v["apart"], v
                    pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic');p.ints=[];draw(p)})()")
                step("sixty areas: one read of the layout, one read of the table, labels inside the plot", many)
            else:
                xic(pg, "364")
                def lr_one():
                    assert not pg.evaluate("hrTrace(E.panels.find(q=>q.type==='xic')._a.sr[0])")
                    # the guarded click (peakq_click.rs) wants an apex within 0.25 min: click at the top of the peak autoEdges finds near 14.3 min
                    at = pg.evaluate("(async()=>{const s=E.panels.find(q=>q.type==='xic')._a.sr[0],e=await autoEdges(s,14.3);let k=nearIdx(s.x,e[0]);for(let j=k;j<=nearIdx(s.x,e[1]);j++)if(s.y[j]>s.y[k])k=j;return s.x[k]})()")
                    bar(pg, ".pnl.xic", "iauto"); click_at(pg, at)
                    wait_for_js(pg, "E.panels.find(q=>q.type==='xic').ints.length>=1")
                    w = pg.evaluate(WINS); assert len(w) == 1 and w[0][0] < at < w[0][1], (w, at)
                    ed = pg.evaluate(f"(async()=>{{const p=E.panels.find(q=>q.type==='xic'),i=p.ints[0],r=JSON.parse(await QUALITA.click(p._a.sr[0].x,p._a.sr[0].y,{at},false,PK,false));return [Math.abs(r.edges[0]-i.a),Math.abs(r.edges[1]-i.b)]}})()")
                    assert max(ed) < 0.02, ed
                    click_at(pg, 5.0)
                    assert pg.evaluate("E.panels.find(q=>q.type==='xic').ints.length") <= 2          # one click = at most one peak, as always
                step("LR: one click on a peak integrates that one peak with the edges of the guarded engine click", lr_one)
            assert_no_miss = pg.evaluate("(window.MZLAB_LR_MISS||[]).length"); assert assert_no_miss == 0, assert_no_miss
        r.close()
    except Exception as e:
        steps.append((f"run {kind}", "FAIL " + str(e)[:300]))
        try: r.close()
        except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
