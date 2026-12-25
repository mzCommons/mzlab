"""An MRM file is unticked, removed or replaced by another one while its channels are still being read: the ticks stay as the user left them and no panel opens for a file that is not shown (tabs.js)."""
# covers: mzlab/web/tabs.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
A, B, C = "FullScan-0min.mzML", "MRM-Sample-0min.mzML", "MRM-Std-18ppm.mzML"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
# __hold(): the requests for the channels of an MRM file wait for __go()
HOLD = """(() => { const real = window.fetch; let on = false, go = () => {}, gate = null; window.__held = 0; window.__left = 0;
  window.__hold = () => { on = true; window.__held = 0; gate = new Promise(ok => { go = ok; }); }; window.__go = () => { on = false; go(); };
  window.fetch = async (u, o) => { if (!on || !/api\\/mrm\\?/.test(String(u && u.url || u))) return real(u, o);
    window.__held++; window.__left++; try { await gate; return await real(u, o); } finally { setTimeout(() => { window.__left--; }, 0); } }; })()"""
SEEN = "() => [E.files.filter(f => f.vis && !f.gone).map(f => f.file), E.panels.map(p => p.type).sort()]"
SOLO = "n => soloFile(E.files.find(f => f.file === n && !f.gone))"
r = Run(port=9299, wd="/tmp/wd_mrm_tick")
def case(p, act, want):
    ctx = r.b.new_context(viewport={"width": 1440, "height": 950}, reduced_motion="reduce")
    ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}")
    pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
    try:
        pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "window.qqReady === true", 60000)
        pg.set_input_files("#pick", [str(EX / n) for n in (A, B, C)]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 3", 60000); ready(pg)
        pg.evaluate(SOLO, A); ready(pg); assert pg.evaluate(SEEN) == [[A], ["chrom", "spec"]], pg.evaluate(SEEN)
        pg.evaluate(HOLD); pg.evaluate("CACHE.clear()"); pg.evaluate("__hold()"); pg.evaluate(SOLO, B); wait_for_js(pg, "__held > 0")
        act(pg); hold(pg, 200); pg.evaluate("__go()"); wait_for_js(pg, "__left === 0"); ready(pg); hold(pg, 400); ready(pg)
        got = pg.evaluate(SEEN); assert got == want, f"{got}, expected {want}"
        return pg.evaluate("E.panels.filter(p => p.type === 'mrm').map(p => (p._a && p._a.sr || []).map(s => E.files[s.k].file)).flat()")
    finally: ctx.close()
try:
    with sync_playwright() as p:
        r.page(p)
        step("«only this file» on another file", lambda: case(p, lambda pg: pg.evaluate(SOLO, A), [[A], ["chrom", "spec"]]))
        step("unticked", lambda: case(p, lambda pg: pg.evaluate("n => setVisOf([E.files.find(f => f.file === n)], false)", B), [[], []]))
        step("removed", lambda: case(p, lambda pg: pg.evaluate("n => removeRow(E.files.find(f => f.file === n))", B), [[], []]))
        def other():
            drawn = case(p, lambda pg: pg.evaluate(SOLO, C), [[C], ["mrm"]]); assert drawn and set(drawn) == {C}, drawn
        step("another MRM file: its panel, with its channels", other)
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
