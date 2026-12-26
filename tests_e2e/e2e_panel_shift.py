# e2e_panel_shift: a side panel opens whole in one paint: no layout shift, nothing arrives later and moves the calculator or the tabs
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
# frames after the opening: the top of the elements that must not move, and whether the panel was painted
WATCH = """(id) => new Promise(done => {
  const sel = {addloss: ['#calcin', '#al-tabs', '#sb-panel-adducts'], lists: ['#lst-q', '#lst-ctl'], qaqc: ['#sb-panel-qaqc > *'], stat: ['#sb-panel-stat > *']}[id];
  let shift = 0, who = []; const po = new PerformanceObserver(l => l.getEntries().forEach(e => { if (!e.hadRecentInput) { shift += e.value; (e.sources || []).forEach(x => who.push(x.node && (x.node.id || x.node.className || x.node.nodeName))); } })); po.observe({ type: 'layout-shift', buffered: false });
  const pane = document.querySelector('#sb-panel-' + id);
  const snap = () => sel.map(s => { if (getComputedStyle(pane).visibility === 'hidden') return 'held'; const e = document.querySelector(s); if (!e) return null; if (getComputedStyle(e).visibility === 'hidden') return 'held'; const r = e.getBoundingClientRect(); return [Math.round(r.top), Math.round(r.height)]; });
  const frames = []; let n = 0;
  BARRA.setTab(id);
  const tick = () => { frames.push(snap()); if (++n < 30) requestAnimationFrame(tick); else { po.disconnect(); done({ who: who.join(','), shift, frames, vis: getComputedStyle(document.querySelector('#sb-pane')).visibility }); } };
  requestAnimationFrame(tick);
})"""
r = Run(port=8884, wd="/tmp/wd_panel_shift")
try:
    with sync_playwright() as p:
        pg = r.page(p, qaqc=True)
        pg.set_input_files("#pick", [mz("B_FullMass-t0")])
        pg.click("text=Load data"); ready(pg); wait_for_js(pg, "!!S.sess && document.querySelector('#sb-panel-adducts').children.length > 0")      # the page of Adducts & losses is drawn in the background after the start
        def check(pid):
            def f():
                pg.evaluate("BARRA.setTab('file')"); wait_for_js(pg, "document.querySelector('#sb-panel-file') && !document.querySelector('#sb-panel-file').hidden"); frames(pg, 3)
                res = pg.evaluate(WATCH, pid)
                assert res["shift"] < 0.001, f"layout shift {res['shift']:.4f} on {res['who']}"
                shown = [fr for fr in res["frames"] if "held" not in fr]                      # a held panel is not painted: only what the student sees counts
                assert shown, "never shown"
                first = shown[0]
                assert all(x is not None for x in first), f"first painted frame incomplete {first}"
                assert all(fr == first for fr in shown), f"moved after the first painted frame: {first} -> {[fr for fr in shown if fr != first][0]}"
            return f
        # as on a busy computer: the sections of Statistics get their code some frames after the first opening
        pg.evaluate("() => { const f = window.loadScript; window.loadScript = n => /^(m:samples-panel|profilo-corpo)\\.js$/.test(n) ? new Promise(r => setTimeout(r, 120)).then(() => f(n)) : f(n); }")
        for pid in ("addloss", "lists", "qaqc", "stat"):
            step(f"{pid}: opens whole, nothing moves", check(pid))
        def late():      # as on a busy computer: the code of the panel arrives some frames after the click
            pg.evaluate("""() => { const c = window.QAQC_CORPO, f = window.loadScript; if (!c) throw new Error('no panel code'); window.QAQC_CORPO = undefined; document.querySelector('#sb-panel-qaqc').innerHTML = '';
              window.loadScript = n => n !== 'qaqc-corpo.js' ? f(n) : new Promise(r => setTimeout(r, 120)).then(() => { window.QAQC_CORPO = c; window.loadScript = f; }); }""")
            check("qaqc")(); assert pg.evaluate("!!window.QAQC_CORPO && document.querySelector('#sb-panel-qaqc').children.length > 0"), "the panel stayed empty"
        step("qaqc: opens whole when its code arrives late", late)
        def rows():
            pg.evaluate("BARRA.setTab('addloss')")
            n = pg.evaluate("document.querySelectorAll('#sb-panel-adducts tr, #sb-panel-adducts .cq-row').length"); assert n >= 4, n
            assert pg.evaluate("!document.querySelector('#sb-panel-addloss').classList.contains('al-pend')"), "still held"
        step("addloss: the adduct rows are in the first frame and the hold is gone", rows)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
