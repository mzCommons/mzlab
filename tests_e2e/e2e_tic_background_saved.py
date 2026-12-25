"""The removal of the chemical background of a TIC is part of the session: after a reload, a close with Undo and a change of the places of the files the panel has the same trace, the same blank and the same area."""
# covers: mzlab/web/explore.js, mzlab/web/file-index.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
A, B, C = "FullScan-5min.mzML", "FullScan-0min.mzML", "FullScan-30min.mzML"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
TIC = "E.panels.find(q => q.type === 'chrom' && q.kind === 'tic')"
SEEN = f"(() => {{ const p = {TIC}, s = p?._a?.sr?.[0]; return p ? [!!p.ticbg?.on, E.files[parseInt(p.ticbg?.blank)]?.file ?? null, p.ints[0]?.area ?? null, s ? Math.max(...s.y) : null] : null; }})()"
def until(pg, want, what):
    t0 = time.time(); got = pg.evaluate(SEEN)
    while got != want and time.time() - t0 < 10: hold(pg, 60); got = pg.evaluate(SEEN)
    assert got == want, f"{what}: {got}, expected {want}"
def again(pg): pg.evaluate("uiSave(true)"); ready(pg); hold(pg, 700); pg.reload(); ready(pg); wait_for_js(pg, f"!!{TIC}?._a"); ready(pg)
r = Run(port=9301, wd="/tmp/wd_ticbg_saved")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 1400})
        def add(names, n): pg.set_input_files("#pick", [str(EX / x) for x in names]); wait_for_js(pg, f"UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === {n}", 60000); ready(pg)
        add([B, C], 2); pg.evaluate("n => soloFile(E.files.find(f => f.file === n))", B); ready(pg)
        def draw(o): pg.evaluate(f"o => {{ const p = {TIC}; COMMANDS.run('spec.display', p, () => {{ p.ticbg = o; }}); draw(p); }}", o); ready(pg); hold(pg, 200); ready(pg)
        pg.evaluate(f"(() => {{ const p = {TIC}, s = p._a.sr[0], x = s.x[s.y.indexOf(Math.max(...s.y))]; addInt(p, s, x - .4, x + .4); }})()"); ready(pg); raw = pg.evaluate(SEEN)
        draw({"on": True}); auto = pg.evaluate(SEEN); assert auto[0] and auto[2] != raw[2], ("the removal changes nothing: the case is not tested", raw, auto)
        def reload(): again(pg); until(pg, auto, "after the reload")
        step("a reload keeps the removal and the area measured on it", reload)
        def undo(): pg.evaluate(f"closePanelWithUndo({TIC})"); ready(pg); pg.evaluate("HISTORY.undo()"); ready(pg); until(pg, auto, "closed and opened again")
        step("closed and opened again by Undo", undo)
        def blank():
            draw({"on": True, "mode": "blank", "action": "subtract", "blank": str(pg.evaluate("n => E.files.findIndex(f => f.file === n)", C))}); want = pg.evaluate(SEEN); assert want[1] == C and want[3] != auto[3], (want, auto)
            again(pg); until(pg, want, "the blank after the reload")
            add([A], 3); pg.evaluate("([a, b]) => reorderFiles(E.files.find(f => f.file === a).k, E.files.find(f => f.file === b).k, true)", [A, B]); ready(pg); again(pg); until(pg, want, "the blank after a file was added and moved")
        step("the blank is saved by its name", blank)
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
