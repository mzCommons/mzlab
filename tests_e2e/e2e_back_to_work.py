"""«Back to work!» after «Sample table» gives the panels back once, in their final size and place (motion on, Chromium, 1400 and 390 px, synthetic files).
Measured from the click to 700 ms later (the entry animations last 200 ms), in the page, one sample per animation frame:
  - draws: every panel canvas is cleared by exactly one draw (CanvasRenderingContext2D.clearRect on the canvases of #dpanels), also not before the click's own frame;
  - layout shift: the sum of the 'layout-shift' entries (PerformanceObserver, input-excluded) is below 0.001;
  - geometry: from the first frame in which every panel has a size, left/top/width/height (getBoundingClientRect, viewport coordinates) move by at most 0.5 px;
  - scroll: scrollY is the one the page had before «Sample table» in the first frame already and never changes (the old code painted one frame at the top first);
  - no second entry: no «tr-drop» animation starts on a panel and the opacity of every panel stays 1 (the old code replayed the fade and the 6 px drop when the class opn-rev left).
Opened from Flow, the same page gives Flow back («Back to work!», Esc), as it was left; a tab or the browser's Back ends the visit."""
# covers: mzlab/web/grafici.js, mzlab/web/area-lavoro.js, mzlab/web/apertura-area.js, mzlab/web/transizioni.css, mzlab/web/eventi.js, mzlab/web/shell.js
import sys, os, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
from lib import *
import synth

step = steps = Steps()

tmp = Path(tempfile.mkdtemp(prefix="backwork_"))
FILES = []
for k, n in enumerate(["S_t000min", "S_t010min", "S_t030min"]):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 10 * k, seed=k + 1); FILES.append(str(p))

# installed once the panels are up; run(ms) clicks «Back to work!» and samples every frame for ms
MEASURE = r"""(() => {
  const L = window.__bw = {draws: new Map(), shifts: 0, anim: 0};
  const clear = CanvasRenderingContext2D.prototype.clearRect;
  CanvasRenderingContext2D.prototype.clearRect = function (...a) { const c = this.canvas; if (L.on && c && c.closest && c.closest('#dpanels')) L.draws.set(c, (L.draws.get(c) || 0) + 1); return clear.apply(this, a); };
  new PerformanceObserver(l => { for (const e of l.getEntries()) if (L.on && !e.hadRecentInput) L.shifts += e.value; }).observe({type: 'layout-shift'});
  document.addEventListener('animationstart', e => { if (L.on && e.animationName === 'tr-drop' && e.target.closest && e.target.closest('.pnl')) L.anim++; }, true);
  window.__bwRun = ms => new Promise(done => {
    const t0 = performance.now(), frames = [];
    L.on = true; L.draws.clear(); L.shifts = 0; L.anim = 0;
    document.querySelector('#backwork').click();
    const f = () => {
      const ps = [...document.querySelectorAll('#dpanels .pnl')];
      frames.push({scroll: scrollY, panels: ps.map(p => { const b = p.getBoundingClientRect(); return {x: b.x, y: b.y, w: b.width, h: b.height, o: +getComputedStyle(p).opacity}; })});
      if (performance.now() - t0 < ms) requestAnimationFrame(f);
      else { L.on = false; done({frames, draws: [...L.draws.values()], canvases: document.querySelectorAll('#dpanels .pnl canvas').length, shifts: L.shifts, anim: L.anim, margin: window.MARG_L, least: Math.round(66 * fz())}); }
    };
    requestAnimationFrame(f);
  });
})()"""

# axis numbers wider than the smallest margin, whatever font the machine has: the line panels then share a margin of their own
WIDE = """(() => { const c = CanvasRenderingContext2D.prototype, d = Object.getOwnPropertyDescriptor(c, 'font');
  Object.defineProperty(c, 'font', {...d, set(v) { d.set.call(this, v); this.letterSpacing = '1.5px'; }}); })()"""

def measure(width, height, wide=False):
    r = Run(port=8975, wd=f"/tmp/wd_back_to_work_{width}")
    try:
        with sync_playwright() as p:
            pg = r.page(p, motion=True, viewport={"width": width, "height": height})
            pg.wait_for_selector("#drop", state="attached")
            try: wait_for_js(pg, "window.qqReady === true", 60000)
            except Exception: raise AssertionError(f"the page did not start: {r.errs[:6]}")
            if wide: pg.evaluate(WIDE)
            pg.set_input_files("#pick", FILES)
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.filter(f => !f.gone).length === 3", 60000)
            pg.wait_for_selector("#dpanels .pnl.chrom canvas", timeout=60000)
            pg.evaluate("document.querySelector('#np-spec').click()")          # a second panel: the page is taller than the window
            wait_for_js(pg, "document.querySelectorAll('#dpanels .pnl canvas').length >= 2", 30000)
            ready(pg)
            pg.evaluate("(() => { const m = document.documentElement.scrollHeight - innerHeight; window.scrollTo(0, Math.min(250, m)); })()"); frames(pg, 3)
            pg.evaluate("document.querySelector('#samptab').addEventListener('click', () => { window.__y0 = scrollY; }, true)")
            y0 = pg.evaluate("scrollY")
            assert y0 >= 100, f"the page must scroll for this test ({y0} px): the scroll that comes back is part of what is measured"
            if width < 900: pg.click("#sb-toggle"); frames(pg, 6)                # the side panel is a sheet on a phone
            pg.click("#samptab"); pg.wait_for_selector("#wtable .samphead", state="visible", timeout=10000); ready(pg)
            pg.wait_for_selector("#backwork", state="visible")
            y = pg.evaluate("window.__y0")                                      # the scroll applyView keeps for the way back
            pg.evaluate(MEASURE)
            # «+» must land the table at the same height as the «Sample table» button (one shared opening path): read here, while the button's table is still open
            top = "(() => Math.round(document.querySelector('#wtable').getBoundingClientRect().top))()"
            t_btn = pg.evaluate(top)
            m = pg.evaluate("window.__bwRun(700)")                              # it clicks «Back to work» itself
            frames(pg, 6); ready(pg)
            if width < 900: pg.click("#sb-toggle"); frames(pg, 6)
            pg.evaluate("document.querySelector('#addf').click()"); pg.wait_for_selector("#wtable .samphead", state="visible", timeout=10000); ready(pg)
            t_add = pg.evaluate(top)
            assert abs(t_add - t_btn) <= 2, f"the table sits at {t_add} px after «+» but {t_btn} px after «Sample table»"
            assert not r.errs or all(e[0] not in ("pageerror",) for e in r.errs), f"page errors: {r.errs}"
            return y, m
    finally:
        r.close()

def check(width, height, wide=False):
    y, m = measure(width, height, wide)
    if wide: assert m["margin"] > m["least"], f"the wide axis numbers must widen the shared margin ({m['margin']} px, least {m['least']} px)"
    fr = [f for f in m["frames"] if f["panels"] and all(q["w"] > 0 and q["h"] > 0 for q in f["panels"])]
    assert fr, "the panels never showed"
    assert m["canvases"] >= 2, f"two panels expected, {m['canvases']} canvases"
    assert m["draws"] == [1] * m["canvases"], f"draws per panel canvas: {m['draws']} (every one must be 1, {m['canvases']} canvases)"
    assert m["shifts"] < 0.001, f"layout shift {m['shifts']:.4f}"
    assert m["anim"] == 0, f"{m['anim']} entry animations (tr-drop) started on the panels"
    ops = [q["o"] for f in fr for q in f["panels"]]
    assert min(ops) == 1, f"a panel faded again (opacity {min(ops)})"
    sc = [f["scroll"] for f in fr]
    assert all(abs(s - y) <= 0.5 for s in sc), f"scrollY {min(sc)}..{max(sc)} after the click, {y} before it"
    for i in range(len(fr[0]["panels"])):
        for k in "xywh":
            v = [f["panels"][i][k] for f in fr]
            assert max(v) - min(v) <= 0.5, f"panel {i} {k} moved {max(v) - min(v):.1f} px between frames"
    print(f"  {width} px: draws {m['draws']}, layout shift {m['shifts']:.5f}, {len(fr)} frames, scrollY {y}")

VIEW = "S.view + ' ' + location.hash + ' ' + document.querySelector('#v-workspace').dataset.work"

def from_flow():
    r = Run(port=8976, wd="/tmp/wd_back_to_work_flow")
    try:
        with sync_playwright() as p:
            pg = r.page(p, viewport={"width": 1400, "height": 800})
            pg.wait_for_selector("#drop", state="attached")
            wait_for_js(pg, "window.qqReady === true", 60000)
            pg.set_input_files("#pick", FILES)
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.filter(f => !f.gone).length === 3", 60000)
            pg.wait_for_selector("#dpanels .pnl.chrom canvas", timeout=60000)
            pg.locator("#nav [data-v=flow]").click()
            pg.wait_for_selector("#flow-page", state="visible", timeout=60000)
            # the settings of Flow need .wasm this job does not build: the mark tells that the same page comes back, not a new one
            pg.evaluate("document.querySelector('#flow-page').dataset.mark = 'left'")
            def visit(button, leave):
                pg.click(button); pg.wait_for_selector("#backwork", state="visible", timeout=10000); ready(pg)
                leave(); frames(pg, 3); ready(pg)
            for button in ("#samptab", "#addf"):
                for leave in (lambda: pg.click("#backwork"), lambda: pg.keyboard.press("Escape")):
                    pg.evaluate("document.activeElement.blur()")
                    visit(button, leave)
                    now = pg.evaluate(VIEW)
                    assert now.startswith("flow #/flow "), f"after {button}: {now}"
                    assert pg.is_visible('#flow-page[data-mark="left"]'), f"the Flow page after {button}"
            # the browser's Back and the Data tab end the visit: Data then shows the panels, and its own visit stays in Data
            for leave in (lambda: pg.go_back(), lambda: pg.locator("#nav [data-v=flow]").click()):
                visit("#samptab", leave)
                assert pg.evaluate(VIEW).startswith("flow #/flow "), pg.evaluate(VIEW)
                pg.locator("#nav [data-v=data]").click(); frames(pg, 3); ready(pg)
                assert pg.evaluate(VIEW) == "data #/data panels", pg.evaluate(VIEW)
                visit("#samptab", lambda: pg.click("#backwork"))
                assert pg.evaluate(VIEW) == "data #/data panels", pg.evaluate(VIEW)
                pg.locator("#nav [data-v=flow]").click(); frames(pg, 3)
            # Drawing has no door to that page
            pg.locator("#nav [data-v=draw]").click(); frames(pg, 3)
            assert not pg.is_visible("#samptab") and not pg.is_visible("#addf") and not pg.is_visible("#backwork")
            assert not [e for e in r.errs if e[0] == "pageerror"], r.errs
    finally:
        r.close()

step("from Flow: «Back to work!» and Esc give Flow back, a tab or the browser's Back end the visit", from_flow)
step("1400 px: the panels come back once, in place (draws, layout shift, scroll, no second fade)", lambda: check(1400, 700))
step("390 px: the panels come back once, in place (draws, layout shift, scroll, no second fade)", lambda: check(390, 700))
step("390 px, wide axis numbers: a draw that ends while the panels are hidden leaves the shared margin alone (one draw per panel on the way back)", lambda: check(390, 700, wide=True))
shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
sys.exit(1 if bad else 0)
