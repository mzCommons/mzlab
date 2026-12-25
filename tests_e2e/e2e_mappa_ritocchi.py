"""Touch-ups of the 2D RT x m/z map: one label per group of peaks in the side spectrum, intensity axis of the XIC under the map, short legend of the difference,
sample selector (also when the map follows the bar), no padlock button, the map keeps its size when points are marked, no «Data» buttons on the margins."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
M = "E.panels.find(q=>q.type==='map')"
steps = []
r = Run(port=8902, wd="/tmp/wd_mapritocchi_e2e")
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:900]))
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        pg = b.new_context(locale="en-US", viewport={"width": 1440, "height": 950}).new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "typeof E !== 'undefined'")
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-30min.mzML")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 2")
        pg.click("#opbtn"); ready(pg); pg.click("#np-map"); ready(pg); wait_for_js(pg, M + "._a")
        pg.evaluate(M + ".el.scrollIntoView({block:'center'})")
        pg.evaluate(M + ".cv.focus()"); pg.keyboard.press("f"); wait_for_js(pg, M + ".el.classList.contains('max')"); ready(pg)
        c = pg.evaluate(f"(()=>{{const c={M}.cv.getBoundingClientRect();return [c.left,c.top,c.width,c.height]}})()")
        def hover(fx, fy):
            pg.mouse.move(c[0] + c[2] * fx, c[1] + c[3] * fy); frames(pg, 3); ready(pg); frames(pg, 3)
        def one_per_group():
            seen = 0
            for fx in (.2, .4, .6, .8):
                for fy in (.3, .5, .7):
                    hover(fx, fy)
                    mz = sorted(float(l["t"]) for l in pg.evaluate(f"({M}._mz.lbls||[]).map(l=>({{t:l.t}}))"))
                    seen += len(mz)
                    for a, q in zip(mz, mz[1:]): assert q - a > 2.5, (a, q, mz)             # no isotope or lower neighbour of a labelled peak
            assert seen, "no label drawn"
        step("side spectrum: labels only on the highest peak of each group", one_per_group)
        def xic_axis():
            hover(.5, .5)
            n = pg.evaluate(f"(()=>{{const s={M}._mz.xc,g=s.getContext('2d'),d=s.width/s.getBoundingClientRect().width,w=Math.round(M.l*d)-2,h=s.height,px=g.getImageData(0,0,w,h).data;let k=0;for(let i=3;i<px.length;i+=4)if(px[i]>0)k++;return k}})()")
            assert n > 30, n                                                                  # tick labels in the left margin
        step("XIC under the map: intensity axis at the left", xic_axis)
        def no_data_buttons():
            assert pg.locator(".pnl.map .tdbtn").count() == 0
            assert pg.evaluate(f"{M}._mz.sp.tabIndex") == 0 and pg.evaluate(f"{M}._mz.xc.tabIndex") == 0       # the table stays on T of the focused chart
        step("no «Data» buttons on the axes", no_data_buttons)
        def no_lock_btn():
            assert pg.locator(".pnl.map [data-nav=maplock]").count() == 0
        step("no «Lock sight» button on the 2D map", no_lock_btn)
        pg.evaluate(M + ".cv.focus()"); pg.keyboard.press("f"); wait_for_js(pg, "!" + M + ".el.classList.contains('max')"); ready(pg)          # back to the page: the panel grows only outside full screen
        def selector():
            def sel(): return pg.locator(".pnl.map select[data-o=k]")
            assert sel().count() == 1 and sel().is_enabled()
            assert [o for o in sel().locator("option").all_inner_texts()] == ["FullScan-0min", "FullScan-30min"], sel().locator("option").all_inner_texts()
            sel().select_option(index=1); wait_for_js(pg, "E.files[" + M + ".k].label === 'FullScan-30min'"); ready(pg)
            assert pg.evaluate(f"E.files[{M}.k].label") == "FullScan-30min"
            pg.evaluate(f"soloFile(E.files[{M}.k])"); wait_for_js(pg, 'E.browse'); ready(pg)           # one file shown: the map follows the bar, the selector still works
            assert sel().is_enabled()
            sel().select_option(index=0); wait_for_js(pg, "E.files[" + M + ".k].label === 'FullScan-0min'"); ready(pg)
            assert pg.evaluate("E.cur") == pg.evaluate(f"{M}.k") or pg.evaluate("E.files[E.cur].label") == "FullScan-0min", pg.evaluate("E.cur")
            assert pg.evaluate(f"E.files[E.cur].label") == "FullScan-0min"
            pg.evaluate("tabFiles().forEach(f=>{f.vis=true});renderFileList();renderNav();redrawAll()"); ready(pg)
        step("sample selector in the map panel (also when the map follows the bar)", selector)
        def mark_keeps_size():
            h = lambda: pg.evaluate(f"{M}.cv.getBoundingClientRect().height")
            pg.evaluate(M + ".el.scrollIntoView({block:'center'})")
            y0, y1 = pg.evaluate(f"[{M}._a.y0,{M}._a.y1]")
            def add(n): pg.evaluate(f"(async()=>{{const p={M};for(let i=0;i<{n};i++)await MAPPA.addPointAt(p,p._a.x0+(p._a.x1-p._a.x0)*(0.1+0.8*Math.random()),p._a.y0+(p._a.y1-p._a.y0)*(0.1+0.8*Math.random()),1)}})()"); ready(pg)
            add(1); pg.wait_for_selector(".pnl.map .mztab tbody tr"); ready(pg); h1 = h()
            add(14); wait_for_js(pg, "document.querySelectorAll('.pnl.map .mztab tbody tr').length >= 10"); ready(pg); h2 = h()
            assert pg.locator(".pnl.map .mztab tbody tr").count() >= 10
            assert abs(h1 - h2) <= 2, (h1, h2)                                                  # same map size with 1 or 15 points
            sc = pg.evaluate("(()=>{const e=document.querySelector('.pnl.map .mzt-sc');return [e.scrollHeight,e.clientHeight,getComputedStyle(e).overflowY]})()")
            assert sc[0] > sc[1] and sc[2] in ("auto", "scroll"), sc                             # the table scrolls
            pg.click(".pnl.map [data-t=clear]"); frames(pg, 3)
            if pg.locator("dialog[open] button").count(): pg.keyboard.press("Enter")
            wait_for_js(pg, "!document.querySelector('.pnl.map .mztab tbody tr')"); ready(pg)
        step("marking many points: the map keeps its size, the table below scrolls", mark_keeps_size)
        def legend():
            pg.evaluate(f"(()=>{{const p={M};p.corr='f'+E.files[0].k;p.ref=E.files[0].k;p.k=E.files[1].k;draw(p)}})()"); wait_for_js(pg, M + ".leg.innerText.includes('More in')"); ready(pg)
            t = pg.evaluate(f"{M}.leg.innerText"); assert "More in " in t and "no difference" in t and "▲" not in t and "orange" not in t, t
            assert len(t) < 220, t
        step("difference map: legend with the file names, end values and the same-colour centre", legend)
        b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
