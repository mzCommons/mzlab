"""Drawing: an edit of one atom redraws that atom, its neighbours and the stereo centres of its molecule, not the whole molecule, and the canvas still
shows what a full redraw shows (change to Ketcher in tools/ketcher_fast_edit.py)."""
# covers: mzlab/web/vendor/ketcher/assets/index-CVWz0NsB.js, mzlab/web/draw.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
# four stereo centres in three groups (&1, or2, abs) and a long chain without any
MOLECULE = "C[C@H](N)C(=O)N[C@@H](C)C(=O)N[C@@H](CO)C(=O)N[C@@H](CC)C(=O)OCCCCCCCCCCCCCCCCCCCC |&1:1,o2:6,a:11,&1:17|"
# every visible element of the canvas, sorted: ids, hidden hover plates and our own labels left out
VISIBLE = """() => { const out = [], walk = n => { for (const e of n.children) { if (/labels$/.test(e.id)) continue; if (e.tagName === 'g') walk(e);
  else if (e.style.display !== 'none') out.push(e.outerHTML.replace(/ id="[^"]*"/g, '')); } }; walk(%s.editor.render.paper.canvas); return out.sort(); }""" % KJ
CENTRE = """i => { const R = %s.editor.render, v = R.ctab.molecule.atoms.get(i).pp, f = document.querySelector('#kframe').getBoundingClientRect(), s = R.paper.canvas.getBoundingClientRect(),
  b = R.paper.canvas.viewBox.baseVal, k = R.options.microModeScale, z = s.width / b.width; return [f.x + s.x + (v.x * k - b.x) * z, f.y + s.y + (v.y * k - b.y) * z]; }""" % KJ
# the largest number of atoms one update redraws
WATCH = "() => { const c = %s.editor.render.ctab, up = c.update.bind(c); window.__drawn = 0; c.update = (...a) => { window.__drawn = Math.max(window.__drawn, c.atomsChanged.size); return up(...a); }; }" % KJ
r = Run(port=9147, wd="/tmp/wd_edit_redraw")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        pg.evaluate("s => %s.setMolecule(s)" % KJ, MOLECULE); wait_for_js(pg, f"{KJ}.editor.struct().atoms.size > 40", timeout=8000)
        total = pg.evaluate(f"{KJ}.editor.struct().atoms.size")
        frames(pg, 5); pg.evaluate(WATCH)
        def tool(name, opts): pg.evaluate("([n, o]) => { %s.editor.tool(n, o); }" % KJ, [name, opts])
        def same(what):
            pg.mouse.move(700, 140); frames(pg, 3)
            now = pg.evaluate(VISIBLE); pg.evaluate("() => { %s.editor.render.update(true); }" % KJ); full = pg.evaluate(VISIBLE)
            assert now == full, (what, [x[:140] for x in now if x not in full][:2], [x[:140] for x in full if x not in now][:2])
        def click(i): pg.mouse.click(*pg.evaluate(CENTRE, i))
        def labels():
            text = " ".join(pg.evaluate(VISIBLE))
            assert "&amp;1" in text and "or2" in text, "no stereo labels on the canvas"
        step("the stereo labels are on the canvas", labels)
        def one_atom():
            pg.evaluate("() => { window.__drawn = 0; }"); tool("atom", {"label": "N"}); click(30); frames(pg, 3)
            assert pg.evaluate(f"{KJ}.editor.struct().atoms.get(30).label") == "N", "the atom did not change"
            n = pg.evaluate("window.__drawn"); assert 1 <= n <= 8, f"{n} of {total} atoms redrawn"
            same("atom")
        step("changing one atom redraws only what depends on it", one_atom)
        def edits():
            for name, opts, i in [("atom", {"label": "O"}, 6), ("charge", 1, 33), ("bond", {"type": 1, "stereo": 0}, 25), ("bond", {"type": 1, "stereo": 1}, 11),
                                  ("bond", {"type": 2, "stereo": 0}, 28), ("eraser", 0, 35), ("eraser", 0, 2)]:
                tool(name, opts); click(i); same((name, i))
        step("after each edit the canvas is the one of a full redraw", edits)
        def back():
            for k in range(5): pg.evaluate("() => { %s.editor.undo(); }" % KJ); same(("undo", k))
            for k in range(3): pg.evaluate("() => { %s.editor.redo(); }" % KJ); same(("redo", k))
        step("the same after undo and redo", back)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
sys.exit(1 if any(x[1] != "ok" for x in steps) else 0)
