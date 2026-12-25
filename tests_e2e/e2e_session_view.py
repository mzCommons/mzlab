"""Long sessions with many files. A ticked file always has a panel: after every panel was closed by hand (high resolution too), after the file of the only panel left is unticked, after a removal; one Undo gives back
the page as it was. After a reload the panels moved by hand among those of another type keep their order, and in a folder where only some files were ticked («Choose») the others stay unticked. Synthetic files only."""
# covers: mzlab/web/samples.js, mzlab/web/lista-file.js, mzlab/web/hidden-panels.js, mzlab/web/tabs.js, mzlab/web/explore.js, mzlab/web/shell.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import misura_lista_molti as mlm
sys.path.insert(0, str(ROOT / "tools"))
import numpy as np, dati_sintetici as ds
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:500]))
IN = Path("/tmp/wd_session_view_in"); shutil.rmtree(IN, ignore_errors=True); IN.mkdir(parents=True)
HR = [IN / f"HR_{i}.mzML" for i in range(2)]
for i, h in enumerate(HR): ds.hr_series(h, np.random.default_rng(20 + i), [(301.1234, 3.0, .06, 2e5), (415.2101, 6.0, .06, 3e5)])
DDA = [IN / "A-t30.mzML", IN / "B-t30.mzML", IN / "C-t0.mzML"]
for i, h in enumerate(DDA[:2]): ds.hr_dda(h, np.random.default_rng(30 + i), kind=("exploris", "fusion")[i])
shutil.copy(HR[0], DDA[2])
LR = [str(EX / f"FullScan-{n}min.mzML") for n in (0, 10)]
PANELS = "E.panels.map(p => [p.type, p.tab, E.files[p.k]?.file ?? null]).sort()"
SHOWN = "E.files.filter(f => f.vis && !f.gone).map(f => f.file)"
ORDER = "E.panels.filter(p => p.full).sort((a, b) => a.y - b.y).map(p => p.tab + ' ' + p.type)"
ROWS = "[ST.files.length, ST.files.filter(f => f.use).length, E.files.filter(f => !f.gone).length]"
SAVED = "JSON.stringify(NB) === nbLast"
r = Run(port=9293, wd="/tmp/wd_session_view")
def case(fn):
    def go():
        ctx = r.b.new_context(viewport={"width": 1440, "height": 900}, reduced_motion="reduce")
        ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}")
        try:
            pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e)))); pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "window.qqReady === true", 60000)
            fn(pg); assert not r.errs, r.errs
        finally: ctx.close()
    return go
def add(pg, files):
    pg.set_input_files("#pick", [str(f) for f in files]); wait_for_js(pg, f"UPBUSY === 0 && OPENNOW.busy() === 0 && {ROWS}[2] >= {len(files)}", 60000); ready(pg)
def saved_reload(pg):
    pg.evaluate("uiSave(true)"); wait_for_js(pg, SAVED); pg.reload(); wait_for_js(pg, "window.qqReady === true && OPENNOW.busy() === 0", 60000); ready(pg)
def box(pg, i): pg.locator("#flst .fl:not(.pr) > input[data-k]").nth(i).click(); ready(pg)
def ticked(files):
    def go(pg):
        add(pg, files); pg.evaluate("setVisOf([E.files[1]], false)"); ready(pg)
        # every panel closed by hand: the last one unticks the files
        for _ in range(6):
            if pg.evaluate("E.panels.length"): pg.evaluate("closePanelWithUndo(E.panels[E.panels.length - 1])"); ready(pg)
        assert pg.evaluate(f"[E.panels.length, {SHOWN}.length]") == [0, 0]
        box(pg, 0); assert pg.evaluate(f"{SHOWN}.length") >= 1 and pg.evaluate("E.panels.map(p => p.type).includes('chrom')"), pg.evaluate(PANELS)
        pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(f"[E.panels.length, {SHOWN}.length]") == [0, 0], "the undo of the tick"
        pg.evaluate("HISTORY.redo()"); ready(pg); full = pg.evaluate(PANELS); assert full, "the redo of the tick"
        # only the spectrum of the first file is left, both files are ticked, the first one goes
        pg.evaluate("setVisOf([E.files[1]], true)"); ready(pg)
        pg.evaluate("closePanelWithUndo(E.panels.find(p => p.type === 'chrom'))"); ready(pg)
        before = pg.evaluate(f"[{PANELS}, {SHOWN}]"); assert before[0] and len(before[1]) == 2 and all(p[0] == "spec" for p in before[0]), before
        only = pg.evaluate("E.panels[0].k"); box(pg, only)
        assert pg.evaluate(f"{SHOWN}.length") == 1 and pg.evaluate("E.panels.length"), "a ticked file and an empty page"
        after = pg.evaluate(PANELS)
        for _ in range(2):
            pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(f"[{PANELS}, {SHOWN}]") == before, ("undo of the untick", pg.evaluate(PANELS), before)
            pg.evaluate("HISTORY.redo()"); ready(pg); assert pg.evaluate(PANELS) == after, ("redo of the untick", pg.evaluate(PANELS), after)
        # the same with a removal
        pg.evaluate("HISTORY.undo()"); ready(pg); pg.evaluate(f"removeRow(E.files[{only}])"); ready(pg)
        assert pg.evaluate(f"{SHOWN}.length") == 1 and pg.evaluate("E.panels.length"), "a removal and an empty page"
        pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(f"[{PANELS}, {SHOWN}]") == before, ("undo of the removal", pg.evaluate(PANELS), before)
    return go
def two_parts(pg):
    # a DDA file is open as two parts and the sample table lists it once: the choice made there holds for both parts and for the row of the loading table
    said = "[...E.files.filter(f => !f.gone && f.file.startsWith('A-')).map(f => [f.type, f.time ?? null, f.color]), [RUOLI.roleOf(ST.files[0]), ST.files[0].time ?? null]]"
    add(pg, DDA[:1]); first = pg.evaluate(said); assert len(first) == 3 and all(x[:2] == ["sample", 30] for x in first[:2]), first
    drawer(pg, "stat"); wait_for_js(pg, "!!document.querySelector('#cmp-tab select[data-m=type]')", 8000)
    pg.select_option("#cmp-tab select[data-m=type]", "blank"); ready(pg)
    blank = pg.evaluate(said); assert blank[0] == blank[1] and blank[0][:2] == ["blank", None] and blank[2] == ["blank", None], blank
    pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(said) == first, ("undo", pg.evaluate(said), first)
    pg.evaluate("HISTORY.redo()"); ready(pg); assert pg.evaluate(said) == blank, ("redo", pg.evaluate(said), blank)
    saved_reload(pg); assert pg.evaluate(said) == blank, ("reload", pg.evaluate(said), blank)
    add(pg, DDA[1:2]); wait_for_js(pg, "E.files.length === 4"); assert pg.evaluate(said) == blank, ("a file added", pg.evaluate(said), blank)
def order(pg):
    add(pg, [LR[0], EX / "MS2-15min.mzML"]); pg.evaluate("setVisOf(E.files, true)"); ready(pg)
    wait_for_js(pg, "['full', 'ms2'].every(t => E.panels.some(p => p.tab === t))")
    was = pg.evaluate(ORDER); pg.evaluate("movePanel(E.panels.filter(p => p.full && p.tab === 'ms2').sort((a, b) => a.y - b.y)[0], -1)"); ready(pg)
    moved = pg.evaluate(ORDER); assert moved != was, moved
    saved_reload(pg); assert pg.evaluate(ORDER) == moved, (pg.evaluate(ORDER), moved)
    # panels of two types saved in the same place (a session of one type at a time) go one under the other
    pg.evaluate("(() => { for (const t of ['full', 'ms2']) { let y = 0; E.panels.filter(p => p.tab === t).forEach(p => { p.y = y; y += p.h + 4; }); } stackBlocks(); })()")
    assert pg.evaluate("Math.max(...E.panels.filter(p => p.tab === 'full').map(p => p.y + p.h)) <= Math.min(...E.panels.filter(p => p.tab === 'ms2').map(p => p.y))"), "blocks that cover each other"
def labels(pg):
    # the third file waits in the list, not open: its name still gives «Groups» a use. The product spectrum of a DDA file follows the Full Scan: it is not «held»
    # (set aside while it loads, as the × of its progress row does. Unticking an open file is a removal: a reload must not bring that one back)
    pg.evaluate("(() => { const g = OPENNOW.given; OPENNOW.given = names => { g(names); OPENNOW.hold(['C-t0.mzML']); OPENNOW.given = g; }; })()")
    pg.set_input_files("#pick", [str(f) for f in DDA]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && ST.files.length === 3", 60000); ready(pg)
    assert not pg.evaluate("OPENNOW.isOpen('C-t0.mzML')"); wait_for_js(pg, "!document.querySelector('#sb-by').hidden")
    times = "[...document.querySelectorAll('#dpanels .rtl')].map(e => e.textContent).filter(Boolean)"; was = pg.evaluate(times); assert len(was) == 2, was
    saved_reload(pg); wait_for_js(pg, "ST.files.length === 3"); assert pg.evaluate(times) == was, (pg.evaluate(times), was)
    assert not pg.evaluate("OPENNOW.isOpen('C-t0.mzML')"); wait_for_js(pg, "!document.querySelector('#sb-by').hidden", 5000)
def choose(pg):
    pg.set_input_files("#pick", mlm.small_files(IN / "many", 52)); pg.wait_for_selector("#askdlg[open]", timeout=60000); pg.click("#askno")
    wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && ST.files.length === 52", 60000)
    pg.evaluate("ST.files.slice(0, 3).forEach(f => OPENNOW.tick(f, true)); renderFiles()"); wait_for_js(pg, "OPENNOW.busy() === 0 && E.files.length === 3", 60000); ready(pg)
    saved_reload(pg); wait_for_js(pg, "ST.files.length === 52"); assert pg.evaluate(ROWS) == [52, 3, 3], pg.evaluate(ROWS)
    # nothing open any more: the rows still wait for a tick
    pg.evaluate("removeAllFiles(E.files.filter(f => !f.gone), 'open')"); wait_for_js(pg, "ST.files.length === 49", 20000)
    saved_reload(pg); wait_for_js(pg, "ST.files.length === 49"); assert pg.evaluate(ROWS) == [49, 0, 0], pg.evaluate(ROWS)
def added(pg):
    # the page is built again from the stored notebook when a file comes and no panel is open: the last changes, not saved yet, must be in it
    fs = mlm.small_files(IN / "many", 52); pg.set_input_files("#pick", fs[:2]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 2", 60000); ready(pg)
    pg.evaluate("setVisOf(E.files, true)"); ready(pg); wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p._a?.sr.length === 2) && " + SAVED)
    pg.evaluate("(() => { const p = E.panels.find(p => p.type === 'chrom'); p._a.sr.forEach(s => addInt(p, s, s.x[1], s.x[s.x.length - 2], true, true)); uiSave(); setVisOf(E.files, false); })()")
    pg.set_input_files("#pick", fs[2:3]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 3", 60000); ready(pg)
    assert not pg.evaluate("E.files.slice(0, 2).some(f => f.vis)"), "the ticks of before came back"
    pg.evaluate("setVisOf(E.files, true)"); ready(pg); n = pg.evaluate("E.panels.reduce((n, p) => n + (p.ints || []).length, 0)"); assert n == 2, f"areas: {n}, expected 2"
with sync_playwright() as p:
    r.b = p.chromium.launch()
    step("low resolution: a ticked file always has a panel, one Undo gives the page back", case(ticked(LR)))
    step("high resolution: a ticked file always has a panel, one Undo gives the page back", case(ticked(HR)))
    step("a role chosen for a file with MS1 and MS2 holds for both parts", case(two_parts))
    step("panels moved among those of another type keep their order after a reload", case(order))
    step("a reload keeps the times over the spectra and the button of the groups", case(labels))
    step("52 files, 3 ticked: a reload opens the same 3", case(choose))
    step("a file added just after a change, with no panel open, keeps the change", case(added))
    r.b.close()
r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
