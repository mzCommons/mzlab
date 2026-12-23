"""«Overlay files» in the spectrum panel, high resolution: every ticked file gives the spectrum of its scan nearest to the click, not only the file clicked; a file whose run does not
cover that time says so in the legend; an average chosen by the user keeps its own interval (#6649). Files that leave the list while a spectrum is on its way are not asked for their nearest scan (#7684). Example files of the site."""
# covers: mzlab/web/spettro.js, mzlab/web/picchi.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

EX = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).replace("\n", " ")[:500]))
SP = "E.panels.find(p => p.type === 'spec' && p.level === 1)"
# per file: what the panel draws, and the scan of that file nearest to the middle of the window, asked to the engine
SEEN = """async () => { const p = %s, t = (p.r0 + p.r1) / 2, out = [];
  for (const x of p._a.data) { const n = await J(`api/nearest_scan?k=${x.f.k}&rt=${t}&level=1`), s = await J(`api/spectrum?k=${x.f.k}&rt0=${n.rt - 1e-4}&rt1=${n.rt + 1e-4}&level=1`);
    out.push({ file: x.f.file, scans: x.d.scans, same: JSON.stringify([...x.d.mz]) === JSON.stringify([...s.mz]) && JSON.stringify([...(x.d.y0 || x.d.y)]) === JSON.stringify([...s.y]), peaks: s.mz.length }); }
  return out; }""" % SP
LEG = "[...%s.leg2.querySelectorAll('span')].map(x => x.textContent.trim())" % SP
r = Run(port=8987, wd="/tmp/wd_overlay_spectrum")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        stage(pg, [str(EX / "HRMS-0min.mzML"), str(EX / "HRMS-10min.mzML")]); open_first(pg); ready(pg)
        def tick():
            k = pg.evaluate("E.files.find(f => f.file.startsWith('HRMS-10min') && f.kind === 'full').k")
            pg.click(f'#flst .fl > input[data-k="{k}"]'); ready(pg)
            pg.locator(".pnl.spec [data-o=all]").first.dispatch_event("click"); ready(pg)
            wait_for_js(pg, SP + "._a?.data.length === 2")
        step("two files ticked, overlay on: two spectra asked", tick)
        def clicks():
            b = pg.locator(".pnl.chrom canvas").first.bounding_box(); bad = []
            for x in (.15, .3, .45, .6, .75):
                was = pg.evaluate(SP + ".r0"); pg.mouse.click(b["x"] + b["width"] * x, b["y"] + b["height"] * .6)
                wait_for_js(pg, f"{SP}.r0 !== {was}"); ready(pg); got = pg.evaluate(SEEN)
                if len(got) != 2 or not all(g["scans"] == 1 and g["same"] and g["peaks"] for g in got): bad.append((x, got))
                assert "average" not in pg.evaluate(SP + ".leg.textContent"), pg.evaluate(SP + ".leg.textContent")
            assert not bad, bad
        step("each click: both files give their nearest scan", clicks)
        # the ticked file is the active one: the window is the one of its scan, and the first file is the one without scans in it
        def outside():
            pg.evaluate("async () => { const p = %s, f = E.files.find(f => f.file.startsWith('HRMS-0min') && f.kind === 'full'); window.__was = f.rt_max; f.rt_max = f.rt_min; await draw(p); }" % SP); ready(pg)
            leg = pg.evaluate(LEG); assert any("HRMS-0min" in t and "no scan" in t for t in leg) and not any("HRMS-10min" in t and "no scan" in t for t in leg), leg
            pg.evaluate("async () => { E.files.find(f => f.file.startsWith('HRMS-0min') && f.kind === 'full').rt_max = window.__was; await draw(%s); }" % SP); ready(pg)
            assert not any("no scan" in t for t in pg.evaluate(LEG)), pg.evaluate(LEG)
        step("a file whose run does not cover the time is marked in the legend", outside)
        def average():
            got = pg.evaluate("async () => { const p = %s; p.averageWindow = [p.r0, p.r1]; await draw(p); const s = p._a.data.map(x => x.d.scans); p.averageWindow = null; return s; }" % SP)
            assert sorted(got) == [0, 1], got
        step("an average chosen by the user keeps its interval", average)
        # an empty window makes the page ask for the nearest scan: here the list is emptied just before the answer that says so
        def closed():
            for several in (True, False):
                asked = pg.evaluate("""async several => { const p = %s, files = E.files, real = window.fetch, asked = []; p.all = several; p.averageWindow = null;
                  p.si = null; p.r0 = several ? 1e-5 : 3e-5; p.r1 = p.r0 + 1e-5; files.forEach(f => { f.__min = f.rt_min; f.rt_min = 0; });
                  window.fetch = async (u, ...a) => { const s = String(u); if (s.startsWith("api/nearest_scan")) asked.push(s); const r = await real(u, ...a); if (s.startsWith("api/spectrum")) E.files = []; return r; };
                  try { await draw(p); } finally { window.fetch = real; E.files = files; files.forEach(f => { f.rt_min = f.__min; delete f.__min; }); }
                  return asked; }""" % SP, several)
                assert not asked, (several, asked)
            assert not pg.evaluate("window.MZLAB_LR_MISS?.length || 0"), pg.evaluate("window.MZLAB_LR_MISS")
        step("files closed while their spectrum is read are asked nothing more", closed)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any("FAIL" in s for _, s in steps) else 0)
