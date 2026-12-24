"""DIA file in the DDA trio: its MS2 are isolation windows fragmented every cycle, not ions picked from the Full Scan. No flag claims a peak,
the empty MS2 panel says so, the «N MS²» list names each window («window m/z lo–hi»), a click on a peak opens the MS2 of the window that holds it
(its band over the Full Scan, no precursor line on the MS2) with the peak in view, and the list closes on a pointerdown outside it (an iPad tap gives no mousedown).
In an MSe file, without isolation windows, the same click opens the MS2 of the same cycle."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import load
sys.path.insert(0, str(ROOT / "tools"))
from synthetic_data_series import dia
from dati_sintetici import _chrom, _scan_ions, _spec, _write
import numpy as np
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_dda_dia.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
d = HERE / "shots" / "ddadia_tmp"; d.mkdir(parents=True, exist_ok=True)
dia(d / "D_DIA-t0.mzML", np.random.default_rng(67))
def mse(path, rng):
    """MSe look-alike: one survey scan, then one scan of all its ions at high energy, without precursor or isolation window. Invented values."""
    rts = np.arange(0.5, 14.0, 0.12); specs, tic = [], []
    for n, rt in enumerate(rts):
        mz, it = _scan_ions(rt, rng, [(364.4, 8.0, 0.06, 2e7), (250.2, 3.0, 0.06, 1e6)]); tic.append(it.sum())
        specs += [_spec(2 * n, rt, mz, it), _spec(2 * n + 1, rt + 0.004, np.sort(rng.uniform(60, 480, 12)), rng.lognormal(8, 0.6, 12), level=2, filt="function 2 MSe")]
    _write(path, specs, [_chrom(0, "TIC", rts, tic)])
mse(d / "E_MSe-t0.mzML", np.random.default_rng(68))
r = Run(port=8979, wd="/tmp/wdddadia")
TRIO = "(()=>{const s1=E.panels.find(p=>p.type==='spec'&&p.duo!=null),c=s1&&E.panels.find(p=>p.id===s1.link),s2=s1&&E.panels.find(p=>p.id===s1.duo);return {c,s1,s2}})()"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [d / "D_DIA-t0.mzML"], 6000, 1)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._a&&t.s1._a.data&&t.s2&&DDA.ready(t.s1.k)&&t.s1._a.markN!=null})()", 60000); ready(pg)
        def match_polarity():
            result = pg.evaluate("""() => {
                const files = E.files;
                const select = (polarity, ...choices) => {
                    E.files = choices.map((p,k) => ({file:"test#"+k, kind:"ms2", polarity:p, k}));
                    E.files.push({file:"other",kind:"ms2",polarity});
                    return DDA.ms2Item({file:"test#full",polarity})?.k ?? null;
                };
                try {
                    return [select("positive","unknown"), select("positive","negative"),
                            select("positive","unknown","positive"), select("unknown","negative","positive"),
                            select("negative",null,"unknown"), select("unknown","negative")];
                } finally { E.files = files; }
            }""")
            assert result == [0, None, 1, None, None, 0], result
        step("MS2 selection respects polarity and rejects ambiguous fallbacks", match_polarity)
        def no_flags():
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const f=E.files[t.s1.k];return {acq:f.acq,dia:DDAMARK.dia(f),flags:t.s1._a.flags.length,markN:t.s1._a.markN,why:t.s1._a.ddaWhy,want:I18N.t('dda.dia.why')}})()"); print(v)
            assert v["dia"] and "DIA" in v["acq"], v
            assert v["flags"] == 0 and v["markN"] == 0 and v["why"] == v["want"], v
        step("a DIA Full Scan: no flag over a peak, the empty MS2 panel says the MS2 are windows", no_flags)
        def listing():
            pg.evaluate("(()=>{const t=" + TRIO + ";setActive(t.s1)})()")      # the window button lives in the bar of the selected panel
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";const b=AZIONI.btn(t.s1,'ddaw');return b&&!b.hidden&&b.getAttribute('aria-disabled')==='false'})()", 30000)
            pg.evaluate("(()=>{const t=" + TRIO + ";AZIONI.btn(t.s1,'ddaw').click()})()"); ready(pg)
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const o=[...t.s1.el.querySelectorAll('.dw-pop [role=option]')].map(x=>x.textContent);return {o,want:I18N.t('dda.win.dia1',{i:1,lo:'120.0',hi:'165.0',rt:'X'}).split(' · ')[0]}})()"); print(v)
            assert len(v["o"]) == 8 and v["want"] in [x.split(" · ")[0] for x in v["o"]], v
            box = pg.evaluate("(()=>{const r=document.querySelector('#flst').getBoundingClientRect();return {x:r.left+r.width/2,y:r.top+r.height/2}})()")
            pg.mouse.click(box["x"], box["y"]); ready(pg)
            assert pg.evaluate("(()=>{const t=" + TRIO + ";return !t.s1.el.querySelector('.dw-pop')})()"), "the list stays open after a click outside"
        step("the «N MS²» list names each isolation window and closes on a pointerdown outside", listing)
        def peak(windows=True):
            at = pg.evaluate("""(()=>{const t=""" + TRIO + """;const a=t.s1._a,d=a.data[0].d,r=t.s1.cv.getBoundingClientRect();let jj=-1;
              for(let i=0;i<d.mz.length;i++) if(d.mz[i]>a.x0&&d.mz[i]<a.x1&&d.mz[i]>125&&d.mz[i]<475&&(jj<0||d.y[i]>d.y[jj])) jj=i;
              const X=v=>M.l+(v-a.x0)/(a.x1-a.x0)*(a.W-M.l-M.r),Y=v=>a.H-M.b-(v/a.ymax)*(a.H-M.t-M.b);
              return {m:d.mz[jj],x:r.left+X(d.mz[jj]),y:r.top+Math.max(M.t+4,Math.min(a.H-M.b-2,Y(d.y[jj])+3))}})()"""); print(at)
            pg.mouse.click(at["x"], at["y"]); ready(pg)
            wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s2.sid!=null&&t.s2._scan})()", 30000)
            if not windows: return
            v = pg.evaluate("(m=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k),j=D.idx.get(t.s2.sid);return {lo:D.lo[j],hi:D.hi[j],m,zoom:t.s1.zoom}})", at["m"]); print(v)
            assert v["lo"] <= v["m"] <= v["hi"], v
            assert v["zoom"][0] < v["m"] < v["zoom"][1], v              # the Full Scan keeps the clicked peak in view, not the centre of the window
        step("a click on a peak opens the MS2 of the window that holds its m/z", peak)
        def follow():
            v = pg.evaluate("""async () => {
                const {s1,s2} = """ + TRIO + """, D = DDA.ready(s1.k), rt0 = D.prt[D.idx.get(s2.sid)];
                const ok = await DDA.follow(s1, 135), i = D.idx.get(s2.sid);
                return {ok, ion:s2.ion, lo:D.lo[i], hi:D.hi[i], zoom:s1.zoom, same: D.prt[i] === rt0, rt0};
            }""")
            assert v.pop("rt0") > 1, v                                   # the cycle shown, not the first of the run
            assert v == {"ok": True, "ion": 135, "lo": 120, "hi": 165, "zoom": [130, 140], "same": True}, v
        step("Follow an off-centre ion selects the containing DIA window of the cycle shown", follow)
        def table_word():
            show_table(pg); cell = pg.inner_text("#flist tr:has(input[data-k=use])")
            assert "DIA" in cell and "DDA" not in cell, cell
        step("the sample table names the mode as the side list does", table_word)
        pg.close(); pg = r.page(p)
        load(pg, [d / "E_MSe-t0.mzML"], 6000, 1)
        wait_for_js(pg, "(()=>{const t=" + TRIO + ";return t.s1&&t.s1._a&&t.s1._a.data&&t.s2&&DDA.ready(t.s1.k)&&t.s1._a.markN!=null})()", 60000); ready(pg)
        def all_ions():
            v = pg.evaluate("(()=>{const t=" + TRIO + ";return {why:t.s1._a.ddaWhy,want:I18N.t('dda.dia.all')}})()"); assert v["why"] == v["want"], v
            peak(windows=False)
            v = pg.evaluate("(()=>{const t=" + TRIO + ";const D=DDA.ready(t.s1.k),j=D.idx.get(t.s2.sid);return {parent:D.parent[j],shown:t.s1._a.data[0].d.sid,mz:t.s2.diaPeak&&t.s2.diaPeak.mz,title:t.s2.title}})()"); print(v)
            assert v["parent"] == v["shown"] and v["mz"] and v["title"] == "MS2", v
        step("an MSe file: a click on a peak opens the MS2 of the same cycle", all_ions)
finally:
    r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " -- " + s))
bad = [e for e in r.errs if e[0] in ("pageerror", "console.error")]
for e in bad: print("ERR", e)
sys.exit(1 if any(s != "ok" for _, s in steps) or bad else 0)
