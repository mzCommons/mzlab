"""Layout stability of the first load: Disegno (direct #/draw) and the Dati landing must not shift after the first paint
(layout-shift sum without recent input <= 0.02), with the CPU slowed 4x so that late scripts really land after the first paint.
The landing also keeps its text size from the first frame (--tz is set in the head, not when settings.js loads)."""
# covers: mzlab/web/draw.js, mzlab/web/first-paint.js, mzlab/web/index.html, mzlab/web/sito.js, mzlab/web/settings.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
LIMIT = 0.02
OBSERVE = """window.__fs = []; (function look() { if (document.body) { const f = getComputedStyle(document.body).fontSize; if (window.__fs[window.__fs.length - 1] !== f) window.__fs.push(f); }
  if (performance.now() < 20000) requestAnimationFrame(look); })();
window.__cls = 0; window.__shifts = [];
new PerformanceObserver(l => { for (const e of l.getEntries()) if (!e.hadRecentInput) { window.__cls += e.value;
  window.__shifts.push([Math.round(e.startTime), +e.value.toFixed(4), (e.sources || []).map(s => s.node && (s.node.id || s.node.className || s.node.tagName)).slice(0, 4)]); } }).observe({type: 'layout-shift', buffered: true});"""
step = steps = Steps()
r = Run(port=8978, wd="/tmp/wd_cls")
try:
    with sync_playwright() as p:
        r.page(p)
        def cold(url, ready, check=None, **ctx_args):
            """CLS of a first load in a fresh context (empty cache and storage) with a 4x slower CPU."""
            c = r.b.new_context(viewport={"width": 1300, "height": 900}, locale="it-IT", **ctx_args); q = c.new_page()
            q.add_init_script(OBSERVE)
            q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}")
            c.new_cdp_session(q).send("Emulation.setCPUThrottlingRate", {"rate": 4})
            q.goto(url); wait_for_js(q, ready, timeout=90000); frames(q, 30)
            cls, shifts = q.evaluate("() => [window.__cls, window.__shifts]")
            if check: check(q)
            c.close()
            assert cls <= LIMIT, f"CLS {cls:.4f} > {LIMIT}: {shifts}"
        step("Disegno at #/draw: no shift after the first paint", lambda: cold(f"http://127.0.0.1:{r.port}/#/draw",
             "document.getElementById('kframe').classList.contains('kwait') === false && !!(window.TPDraw && TPDraw.ready())"))
        def one_size(q):
            fs = q.evaluate("window.__fs")
            assert len(fs) == 1, f"the text size changed after the first frame: {fs}"
        step("Dati landing: no shift and one text size from the first frame", lambda: cold(f"http://127.0.0.1:{r.port}/",
             "window.qqReady === true && typeof BARRA !== 'undefined' && !!document.querySelector('#stbar .tb')", one_size))
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
