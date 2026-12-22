"""The RT x m/z map drawn with fewer pixels than the rows (or scans) of its grid: a row of one bin with a strong ion stays visible at every panel height, in the whole view
and in a zoomed one (the browser alone skips whole rows when it shrinks a picture). The saved image is a copy of the panel."""
# covers: mzlab/web/mappa-render.js, mzlab/web/mappa.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
M = "E.panels.find(q=>q.type==='map')"
steps = []
r = Run(port=int(os.environ.get("MZLAB_TEST_PORT", "8993")), wd="/tmp/wd_map_shrink")
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:900]))
# the matrix of the open file becomes one bright row of cells; `bright` counts the rows of pixels that show it, read on a copy of the canvas
SET = """(() => { const p = %s, k = [...CACHE.keys()].find(k => k.startsWith('g')); window.__row = f => CACHE.get(k).then(A => { A.m.fill(0); const j = Math.round(A.nmz * f);
  for (let i = 0; i < A.nrt; i++) A.m[i * A.nmz + j] = 1000; p._img = null; window.__mz = A.mz0 + (j + .5) * A.dmz; return { nmz: A.nmz, nrt: A.nrt }; }); })()""" % M
BRIGHT = """(async () => { const p = %s; await drawMap(p); const c = p.cv, a = p._a, d = c.width / c.clientWidth, x = Math.round((a.X(a.x0) + a.X(a.x1)) / 2 * d), y0 = Math.ceil(a.Y(a.y1) * d) + 1, h = Math.floor(a.Y(a.y0) * d) - y0 - 1;
  const s = document.createElement('canvas'); s.width = 1; s.height = h; const g = s.getContext('2d'); g.drawImage(c, x, y0, 1, h, 0, 0, 1, h); const b = g.getImageData(0, 0, 1, h).data, at = [];
  for (let i = 0; i < h; i++) if (b[i * 4] > 200 && b[i * 4 + 2] < 90) at.push(y0 + i); return { at, want: a.Y(window.__mz) * d, h }; })()""" % M
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")])
        pg.click("#opbtn"); ready(pg); pg.click("#np-map"); ready(pg); wait_for_js(pg, f"!!{M}._a")
        pg.evaluate(SET)
        def heights():
            lost, shrunk = [], 0
            for f in (0.31, 0.5, 0.6234):
                grid = pg.evaluate(f"__row({f})")
                for h in range(160, 460, 23):
                    pg.evaluate(f"(() => {{ const p = {M}; p.h = {h}; p.el.style.height = '{h}px'; p.cv.style.height = '{h - 60}px'; }})()")
                    q = pg.evaluate(BRIGHT); shrunk += q["h"] < grid["nmz"]
                    if not q["at"] or min(abs(y + 0.5 - q["want"]) for y in q["at"]) > 1.5: lost.append((f, h, q))
            print("views smaller than the grid:", shrunk, "of 42; lost:", len(lost))
            assert shrunk > 20 and not lost, lost[:3]
        step("a bright row stays at every height", heights)
        def zoomed():
            pg.evaluate(f"(() => {{ const p = {M}, s = p.el.querySelector('[data-mz=rend]'); s.value = 'detail'; s.dispatchEvent(new Event('change')); const [a, b] = p._a.fullY; p.zoomY = [a + (b - a) * .2, a + (b - a) * .8]; draw(p); }})()")
            wait_for_js(pg, f"!!{M}._mz.reg"); ready(pg); n0 = pg.evaluate(f"{M}._mz.regSeq"); pg.wait_for_timeout(700)
            assert pg.evaluate(f"{M}._mz.regSeq") == n0, "the same region is asked again and again"
            lost, shrunk = [], 0
            for f in (0.35, 0.5, 0.6234):
                n = pg.evaluate(f"(() => {{ const R = {M}._mz.reg, j = Math.round(R.nmz * {f}); R.q.fill(0); for (let i = 0; i < R.nrt; i++) R.q[i * R.nmz + j] = 255; R.few = null; R.off = MAPREND.image(R.q, R.nrt, R.nmz, lutSeq(mapPal())); window.__mz = R.mz0 + (j + .5) * R.dmz; return R.nmz / (R.mz1 - R.mz0) * ({M}._a.y1 - {M}._a.y0); }})()")
                for h in range(200, 460, 23):
                    pg.evaluate(f"(() => {{ const p = {M}; p.h = {h}; p.el.style.height = '{h}px'; p.cv.style.height = '{h - 60}px'; }})()")
                    held = pg.evaluate(f"(() => {{ const R = {M}._mz.reg; window.__R = R; return !!R; }})()"); q = pg.evaluate(BRIGHT); shrunk += q["h"] < n
                    assert held and pg.evaluate(f"{M}._mz.reg === __R"), "the region was read again"
                    if not q["at"] or min(abs(y + 0.5 - q["want"]) for y in q["at"]) > 1.5: lost.append((f, h, q))
            print("zoomed views smaller than the region:", shrunk, "of 36; lost:", len(lost))
            assert shrunk > 10 and not lost, lost[:3]
        step("a bright row stays at every height, zoomed", zoomed)
        def cost():
            t = pg.evaluate(f"(async () => {{ const p = {M}; const t0 = performance.now(); for (let i = 0; i < 20; i++) await drawMap(p); return (performance.now() - t0) / 20; }})()")
            first = pg.evaluate("""(() => { const n = 1000, q = new Uint8Array(n * n * 2), a = MAPREND.axis(0, n, n, 700), b = MAPREND.axis(0, 2 * n, 2 * n, 500); const t0 = performance.now(); MAPREND.shrink(q, 2 * n, false, a, b); return performance.now() - t0; })()""")
            print("redraw of the same view:", round(t, 2), "ms; first reduction of 1000 x 2000 cells:", round(first, 1), "ms")
            assert first < 300, first
        step("cost", cost)
        r.b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
