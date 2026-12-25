"""The answer of a file that is no longer shown arrives after the one of the file on screen: an XIC (a chromatogram takes the same way), an MRM panel and a 2D map keep the file shown (grafici.js drawLines and drawMap). The requests of one file are held in the page and let go when the other file is drawn. Example files only."""
# covers: mzlab/web/grafici.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:500]))
# __hold(k, what): the requests of file k with `what` in their name wait for __go(); __left: how many still wait or are being answered
HOLD = """(() => { const real = window.fetch; let k = null, what = '', go = () => {}, gate = null; window.__left = 0; window.__held = 0;
  window.__hold = (n, w) => { k = String(n); what = w; window.__held = 0; gate = new Promise(ok => { go = ok; }); }; window.__go = () => { k = null; go(); };
  window.fetch = async (u, o) => { const s = String(u && u.url || u);
    if (k === null || !s.includes('api/' + what) || new URL(s, location.href).searchParams.get('k') !== k) return real(u, o);
    window.__left++; window.__held++; try { await gate; return await real(u, o); } finally { setTimeout(() => { window.__left--; }, 0); } }; })()"""
SR = "id => { const p = E.panels.find(q => q.id === id); return p && p._a && p._a.sr ? [...new Set(p._a.sr.map(s => E.files[s.k].file))] : null; }"
def until(pg, js, arg, want, what):
    t0 = time.time(); got = pg.evaluate(js, arg)
    while got != want and time.time() - t0 < 30: frames(pg); got = pg.evaluate(js, arg)
    assert got == want, f"{what}: {got}, expected {want}"
def let_go(pg):
    assert pg.evaluate("__held") > 0, "no request of the other file was held: the case is not tested"
    pg.evaluate("__go()"); wait_for_js(pg, "__left === 0"); ready(pg); frames(pg, 6)
r = Run(port=9294, wd="/tmp/wd_late_answer")
def page(p, names):
    ctx = r.b.new_context(viewport={"width": 1440, "height": 2200}, reduced_motion="reduce")
    ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}")
    pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e)))); pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "window.qqReady === true", 60000)
    pg.set_input_files("#pick", [str(EX / n) for n in names]); wait_for_js(pg, f"UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === {len(names)}", 60000)
    pg.evaluate(HOLD); return ctx, pg
def lines(names, make, what):
    def go():
        ctx, pg = page(p, names)
        try:
            a, b = (pg.evaluate("n => E.files.find(f => f.file === n).k", n) for n in names)
            pg.evaluate("k => soloFile(E.files[k])", b); ready(pg)
            # nothing of file a is remembered: its answers come late. A new panel is asked for on file a, then the arrows of the bar go back to file b
            pg.evaluate("CACHE.clear()"); pg.evaluate("([k, w]) => __hold(k, w)", [a, what]); pg.evaluate("k => activeFile(k)", a)
            ids = pg.evaluate(make); assert ids, "no panel"
            wait_for_js(pg, "__held > 0"); frames(pg, 6); pg.evaluate("k => activeFile(k)", b)
            for i in ids: until(pg, SR, i, [names[1]], "the file shown")
            let_go(pg)
            got = [pg.evaluate(SR, i) for i in ids]; assert got == [[names[1]]] * len(ids), f"after the late answer: {got}"
            assert pg.evaluate("E.files.filter(f => f.vis).map(f => f.file)") == [names[1]]
        finally: ctx.close()
    return go
# with the labels of the peaks on, their answer draws the panel again and hides the defect for the slower ones: off here
XIC = "() => { const x = addPanel('xic', {}); x.etpk = false; addTrace(x, 451.7, ''); draw(x); return [x.id]; }"
MRM = "() => E.panels.filter(q => ESP.mrm(q)).map(q => q.id)"
def maps():
    names = ["FullScan-0min.mzML", "FullScan-30min.mzML"]; ctx, pg = page(p, names)
    try:
        a, b = (pg.evaluate("n => E.files.find(f => f.file === n).k", n) for n in names)
        pg.evaluate("setVisOf(E.files, true)"); ready(pg)
        i = pg.evaluate("k => addPanel('map', { k }).id", b); AT = "id => { const q = E.panels.find(x => x.id === id); return q._a && q._a.f ? q._a.f.file : null; }"
        until(pg, AT, i, names[1], "first drawing"); ready(pg)
        whole = "id => { const v = E.panels.find(x => x.id === id)._a.grid.v; let s = 0; for (const x of v) s += x; return s; }"; sum_b = pg.evaluate(whole, i)
        pg.evaluate("CACHE.clear()"); pg.evaluate("k => __hold(k, 'map')", a)
        show = "([id, k]) => { const q = E.panels.find(x => x.id === id); q.k = k; ctl(q); draw(q); }"      # the file chosen in the header of the map
        pg.evaluate(show, [i, a]); wait_for_js(pg, "__held > 0"); hold(pg, 30); pg.evaluate(show, [i, b]); hold(pg, 30)      # two maps in 12 ms are one drawing
        let_go(pg); got = pg.evaluate(AT, i); assert got == names[1], f"after the late answer: {got}"
        assert pg.evaluate(whole, i) == sum_b, "the matrix is the one of the file shown"
    finally: ctx.close()
with sync_playwright() as p:
    r.b = p.chromium.launch()
    step("XIC: a late answer of a hidden file is not drawn", lines(["FullScan-0min.mzML", "FullScan-30min.mzML"], XIC, "xic"))
    step("MRM: a late answer of a hidden file is not drawn", lines(["MRM-Sample-0min.mzML", "MRM-Sample-30min.mzML"], MRM, "mrm"))
    step("2D map: a late answer of the file shown before is not drawn", maps)
    r.b.close()
r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
