"""A file removed from the session stays removed when the page is reloaded inside the 6 s of the undo (lr-sessione.js endRemovals), once and twice, one file or all of them; a second tab opened in
those 6 s does not take the file away from the undo of the first one (the lock of history.js undoHeld). Synthetic files only."""
# covers: mzlab/web/lr-sessione.js, mzlab/web/lr.js, mzlab/web/lista-file.js, mzlab/web/history.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import misura_lista_molti as mlm
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:500]))
OPEN = "E.files.filter(f => !f.gone).map(f => f.file)"
ROWS = "ST.files.map(f => f.name)"
SAVED = "async () => { const nb = await (await fetch('api/notebook')).json(); return ((nb.ui || {}).files || []).filter(f => f.gone).length; }"
COPIES = ("async () => { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('files'); const l = [];"
          " for await (const k of d.keys()) l.push(k); return l.sort(); }")
HELD = "async () => (await navigator.locks.query()).held.filter(l => l.name.startsWith('mzlab-undo:')).length"
def until(pg, js, want, what, ms=30000):
    t0 = time.time(); got = pg.evaluate(js)
    while got != want and (time.time() - t0) * 1000 < ms: frames(pg); got = pg.evaluate(js)
    assert got == want, f"{what}: {got!r}, expected {want!r}"
def started(pg, n):
    wait_for_js(pg, "window.qqReady === true", 60000); wait_for_js(pg, f"UPBUSY === 0 && OPENNOW.busy() === 0 && {OPEN}.length === {n}", 30000)
r = Run(wd="/tmp/wd_removed_reload")
files = mlm.small_files(Path("/tmp/wd_removed_reload_in"), 3); names = [os.path.basename(f) for f in files]
def case(fn):
    def go():
        ctx = r.b.new_context(viewport={"width": 1440, "height": 900}, reduced_motion="reduce")
        ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}")
        try:
            pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e)))); pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "window.qqReady === true", 60000)
            pg.set_input_files("#pick", files); started(pg, 3); fn(ctx, pg)
        finally: ctx.close()
    return go
def remove(pg, js, n):
    pg.evaluate(js); until(pg, SAVED, n, "removed files in the saved work", 5000)
def one(ctx, pg):
    remove(pg, f"removeRow(E.files.find(f => f.file === {names[1]!r}))", 1)
    left = [names[0], names[2]]
    for turn in ("first", "second"):
        pg.reload(); started(pg, 2)
        assert pg.evaluate(OPEN) == left and pg.evaluate(ROWS) == left, f"{turn} reload: open {pg.evaluate(OPEN)}, rows {pg.evaluate(ROWS)}"
        pg.evaluate("uiSave(true)"); until(pg, SAVED, 0, "removed files in the saved work")
    until(pg, COPIES, left, "copies in the browser")
def every(ctx, pg):
    remove(pg, "removeAllFiles()", 3)
    pg.reload(); started(pg, 0)
    assert pg.evaluate(ROWS) == [], pg.evaluate(ROWS)
    until(pg, COPIES, [], "copies in the browser"); until(pg, SAVED, 0, "removed files in the saved work")
    # the same file added again is a new one: a reload keeps it
    pg.set_input_files("#pick", files[:1]); started(pg, 1); pg.evaluate("uiSave(true)"); until(pg, "async () => ((await (await fetch('api/notebook')).json()).session || []).length", 1, "files in the saved session")
    pg.reload(); started(pg, 1); assert pg.evaluate(OPEN) == names[:1]
def two_tabs(ctx, pg):
    remove(pg, f"removeRow(E.files.find(f => f.file === {names[1]!r}))", 1); until(pg, HELD, 1, "locks of the undo")
    b = ctx.new_page(); b.goto(f"http://127.0.0.1:{r.port}/"); started(b, 2)
    assert names[1] in b.evaluate(COPIES), "the second tab freed a file whose undo the first one offers"
    pg.bring_to_front(); pg.evaluate("HISTORY.undo()"); started(pg, 3); until(pg, HELD, 0, "locks after the undo")
    assert names[1] in pg.evaluate(COPIES)
with sync_playwright() as p:
    r.b = p.chromium.launch()
    step("one file removed, the page reloaded twice: it does not come back", case(one))
    step("all the files removed, the page reloaded: the list is empty and the copies are gone", case(every))
    step("a second tab opened during the undo leaves the copy to the first", case(two_tabs))
    r.b.close()
r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
