"""The map keeps the files it was given: quick undo and redo put each list of marks back on its own file, a removed reference is never replaced by the file that takes
its place in the list (map and reference of the session), and the picture is drawn at the size it is shown, so the pointer reads the values of the axes."""
# covers: mzlab/web/mappa.js, mzlab/web/file-index.js, mzlab/web/grafici.js, mzlab/web/mappa-tabella.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
M = "E.panels.find(q=>q.type==='map')"
K = "(s=>E.files.find(f=>f.file.startsWith(s)&&!f.gone).k)"
step = Steps()
r = Run(port=9150, wd="/tmp/wd_map_pair_changes")
def drawn(pg): return pg.evaluate(f"(()=>{{const a={M}._a;return [a.f.file,a.ref?.file??null]}})()")
def marks(pg): return pg.evaluate("Object.fromEntries(Object.entries(NB.mappaPunti||{}).filter(([,l])=>l.length).map(([k,l])=>[k.split('|')[0].replace('.mzML',''),l.map(q=>q.note)]))")
def many(pg, what, n):
    pg.evaluate(f"(()=>{{for(let i=0;i<{n};i++)HISTORY.{what}()}})()"); frames(pg, 4); ready(pg)      # with no pause: the map of the first step is not drawn yet
def remove(pg, name, left):
    pg.evaluate(f"removeRow(E.files[{K}('{name}')])"); wait_for_js(pg, f"E.files.length === {left}", 15000); ready(pg)      # until the removal is final (6 s)
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz(f"B_FullMass-{t}") for t in ("t60", "t0", "t45", "t10")]); wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 4")
        pg.click("text=Load data"); ready(pg); pg.evaluate("setVisOf(E.files,true)"); ready(pg)
        def show(name): pg.evaluate(f"(()=>{{const s={M}.el.querySelector('select[data-o=k]');s.value=String({K}('{name}'));s.dispatchEvent(new Event('change',{{bubbles:true}}))}})()"); ready(pg); wait_for_js(pg, f"{M}._a?.f.file.startsWith('{name}')")
        def mark(note): pg.evaluate(f"n=>{{const p={M};COMMANDS.run('map.marks',p,()=>MAPPA.pts(p).push({{rt:5,mz:200,note:n,shape:'circle'}}))}}", note)
        pg.click("#np-map"); ready(pg); wait_for_js(pg, f"!!{M}._a")
        def sizes():
            pg.click("#np-map"); ready(pg); wait_for_js(pg, "E.panels.filter(q=>q.type==='map').length === 2 && E.panels.every(q=>q.type!=='map'||q._a)"); frames(pg, 6); ready(pg)
            pg.evaluate(f"MAPPA.setCorr({M},'f'+{K}('B_FullMass-t45'))"); wait_for_js(pg, f"!!{M}._a.ref"); frames(pg, 6); ready(pg)
            got = pg.evaluate("E.panels.filter(q=>q.type==='map').map(q=>[q._a.H,q.cv.clientHeight])")
            assert all(a == b for a, b in got), f"drawn and shown heights: {got}"
            for v in ("auto", "tract", "auto"):      # the header is folded on the frame after the drawing
                pg.evaluate(f"setCorr({M},'{v}')"); frames(pg, 8); ready(pg); got = pg.evaluate(f"[{M}._a.H,{M}.cv.clientHeight]"); assert got[0] == got[1], f"{v}: drawn and shown heights {got}"
            pg.evaluate(f"(async()=>{{const p={M};ctl(p);await draw(p);fitHdSoon(p)}})()"); frames(pg, 8); ready(pg); got = pg.evaluate(f"[{M}._a.H,{M}.cv.clientHeight]")      # the header is folded after the check of the size, in the same frame
            assert got[0] == got[1], f"header folded late: drawn and shown heights {got}"
            pg.evaluate(f"E.panels.filter(q=>q.type==='map').pop().el.querySelector('.x').click();MAPPA.setCorr({M},'')"); wait_for_js(pg, f"!{M}._a.ref"); ready(pg)
        step("a second map and a subtraction are drawn at the height they are shown, and so is a background", sizes)
        def quick():
            show("B_FullMass-t0"); pg.evaluate("HISTORY.clear()"); mark("a"); mark("b"); show("B_FullMass-t10"); mark("c"); mark("d")
            full = {"B_FullMass-t0": ["a", "b"], "B_FullMass-t10": ["c", "d"]}; assert marks(pg) == full, marks(pg)
            many(pg, "undo", 4); assert marks(pg) == {"B_FullMass-t0": ["a"]} and drawn(pg)[0] == "B_FullMass-t0.mzML", (marks(pg), drawn(pg))
            many(pg, "redo", 4); assert marks(pg) == full, marks(pg)
        step("four quick undos and redos leave the marks on their own files", quick)
        def own():
            show("B_FullMass-t45"); pg.evaluate(f"MAPPA.setCorr({M},'f'+{K}('B_FullMass-t10'))"); ready(pg); assert drawn(pg) == ["B_FullMass-t45.mzML", "B_FullMass-t10.mzML"], drawn(pg)
            remove(pg, "B_FullMass-t10", 3); assert drawn(pg) == ["B_FullMass-t45.mzML", None], f"the map subtracts a file nobody chose: {drawn(pg)}"
        step("the file subtracted by the map is removed: nothing is subtracted", own)
        def session():
            show("B_FullMass-t0"); pg.evaluate(f"(()=>{{SUBREF.set('full',true);S.ref.k={K}('B_FullMass-t45');SUBREF.refresh('full',true)}})()"); ready(pg)
            eff = "['chrom','spec','map'].map(t=>SUBREF.eff(E.panels.find(q=>q.type===t))?.file.file)"
            pg.evaluate(f"Object.assign({M},{{corr:'',ref:''}})"); assert pg.evaluate(eff) == ["B_FullMass-t45.mzML"] * 3, pg.evaluate(eff)
            remove(pg, "B_FullMass-t45", 2); assert pg.evaluate("S.ref.k") == "auto", pg.evaluate("S.ref.k")
            assert pg.evaluate(eff) == ["B_FullMass-t0.mzML"] * 3, f"not the time 0 of the automatic choice: {pg.evaluate(eff)}"
        step("the reference of the session is removed: the automatic one again, on every panel", session)
finally:
    r.close()
for s in step: print(s)
bad = [e for e in r.errs if e[0] == "pageerror"]
if bad or any(s[1] != "ok" for s in step): r.report()
assert len(step) == 4 and all(s[1] == "ok" for s in step) and not bad
