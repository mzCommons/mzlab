"""Draw: the arrow for several steps is one object made of two of Ketcher's arrows in line. It is drawn with one drag, selected, moved, stretched, erased and labelled as one, each in one
step of undo and redo, and a saved .ket gives it back. Run from the repo root: python3 tests_e2e/e2e_draw_steps_arrow.py"""
# covers: mzlab/web/disegno-steps-arrow.js, mzlab/web/disegno-schema.js, mzlab/web/disegno-riquadri.js, mzlab/web/disegno-tavolozza.js, mzlab/web/draw.js
import json, sys, tempfile
from lib import Run, Steps, free_port, sync_playwright, wait_for_js

step = steps = Steps()
KET = "document.querySelector('#kframe').contentWindow.ketcher"
ARROWS = f"[...{KET}.editor.struct().rxnArrows.values()].map(a => a.pos.map(p => [p.x, p.y])).sort((a, b) => a[0][0] - b[0][0])"
near = lambda a, b: all(abs(x - y) < 0.03 for x, y in zip(a, b))
arrows = lambda pg: pg.evaluate(ARROWS)
selected = lambda pg: len(pg.evaluate(f"{KET}.editor.selection()?.rxnArrows || []"))


def pair(pg):
    """The two outer ends, after checking that the arrows are two halves of one line."""
    a = arrows(pg); assert len(a) == 2, a
    (p, m), (n, q) = a
    assert near(m, n) and near(m, [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]), a
    return p, q


def at(pg, point):
    """Page coordinates of a point of the drawing."""
    return pg.evaluate("""([x, y]) => { const f = document.querySelector('#kframe'), r = f.contentWindow.ketcher.editor.render, o = r.options, b = r.paper.canvas.getBoundingClientRect(), v = r.viewBox, g = f.getBoundingClientRect(), z = b.width / v.width;
      return [g.x + b.x + (x * o.microModeScale - v.minX) * z, g.y + b.y + (y * o.microModeScale - v.minY) * z]; }""", point)


def drag(pg, a, b):
    pg.mouse.move(*a); pg.mouse.down()
    for k in (.3, .6, 1): pg.mouse.move(a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k)
    pg.mouse.up()


def tool(pg, name): pg.evaluate(f"n => {{ {KET}.editor.tool(...n); }}", name)
def count(pg, n): wait_for_js(pg, f"{KET}.editor.struct().rxnArrows.size === {n}")
undo = lambda pg: pg.evaluate(f"() => {{ {KET}.editor.undo(); }}")
redo = lambda pg: pg.evaluate(f"() => {{ {KET}.editor.redo(); }}")


with sync_playwright() as pw:
    run = Run(port=free_port(), wd=tempfile.mkdtemp(prefix="draw_steps_"))
    try:
        pg = run.page(pw, draw_cards=True, viewport={"width": 1280, "height": 800})
        pg.click("#nav [data-v=draw]"); wait_for_js(pg, "window.TPDraw?.ready()", 60000)
        box = pg.locator("#kframe").bounding_box(); X, Y = box["x"] + 250, box["y"] + 320

        def choose(kind):
            pg.evaluate("k => document.querySelector(`[data-scheme-arrow=${k}]`).click()", kind)
            wait_for_js(pg, f"(e => e._tool.addTool?.mode === 'open-angle' && (e.mzlabPairTool === e._tool) === {json.dumps(kind == 'steps')})({KET}.editor)")

        def draw():
            choose("steps"); drag(pg, (X, Y), (X + 160, Y)); count(pg, 2); p, q = pair(pg)
            assert q[0] - p[0] > 2, (p, q)
            undo(pg); assert arrows(pg) == []
            redo(pg); assert pair(pg) == (p, q)
            choose("forward"); drag(pg, (X, Y + 120), (X + 160, Y + 120)); count(pg, 3)
            undo(pg); count(pg, 2)
            choose("steps"); drag(pg, (X, Y + 120), (X + 160, Y + 120)); count(pg, 4); undo(pg); count(pg, 2)
        step("one drag draws the pair, one undo takes it back, and the plain arrow stays plain", draw)

        def move():
            tool(pg, ["select", "rectangle"]); p, q = pair(pg)
            a = at(pg, [p[0] + (q[0] - p[0]) * .25, p[1]]); drag(pg, a, (a[0] + 40, a[1] + 60)); p2, q2 = pair(pg)
            assert p2[1] > p[1] + .5 and near([q2[0] - p2[0], q2[1] - p2[1]], [q[0] - p[0], q[1] - p[1]]) and selected(pg) == 2, (p2, q2)
            undo(pg); assert near(pair(pg)[0], p)
            a = at(pg, [(p[0] + q[0]) / 2, p[1]]); drag(pg, a, (a[0], a[1] + 60)); p3, q3 = pair(pg)          # the middle head is no end to pull
            assert p3[1] > p[1] + .5 and near([q3[0] - p3[0]], [q[0] - p[0]]), (p3, q3)
            undo(pg)
        step("a drag on one half or on the middle head moves the whole", move)

        def stretch():
            pg.evaluate(f"() => {{ {KET}.editor.selection(null); }}"); p, q = pair(pg); a = at(pg, q)
            drag(pg, a, (a[0] + 80, a[1] + 50)); p2, q2 = pair(pg)
            assert near(p2, p) and q2[0] > q[0] + .5 and q2[1] > q[1] + .3, (p2, q2)
            undo(pg); assert near(pair(pg)[1], q); redo(pg); assert near(pair(pg)[1], q2); undo(pg)
            a = at(pg, p); drag(pg, a, (a[0] - 60, a[1])); p3, q3 = pair(pg)
            assert near(q3, q) and p3[0] < p[0] - .5, (p3, q3)
            undo(pg); assert near(pair(pg)[0], p)
        step("a pull on an outer end stretches both halves", stretch)

        def erase():
            p, q = pair(pg); spot = at(pg, [p[0] + (q[0] - p[0]) * .75, p[1]])
            pg.evaluate(f"() => {{ {KET}.editor.selection(null); }}"); tool(pg, ["eraser", 1]); pg.mouse.move(*spot); pg.mouse.click(*spot); count(pg, 0)
            undo(pg); assert near(pair(pg)[1], q); redo(pg); assert arrows(pg) == []; undo(pg); pair(pg)
        step("the eraser takes both halves, one undo brings them back", erase)

        def keep():
            ket = {"ket_version": "2.0.0", "root": {"nodes": [{"$ref": "mol0"}, {"$ref": "mol1"}, *[{"type": "arrow", "data": {"mode": "open-angle", "pos": [{"x": x, "y": .25, "z": 0}, {"x": x + 1.5, "y": .25, "z": 0}]}} for x in (2, 3.5)]]},
                   **{f"mol{i}": {"type": "molecule", "atoms": [{"label": "C", "location": [x, 0, 0]}, {"label": e, "location": [x + .87, .5, 0]}], "bonds": [{"type": 1, "atoms": [0, 1]}]} for i, x, e in ((0, 0, "O"), (1, 6, "N"))}}
            pg.evaluate(f"k => {KET}.setMolecule(k)", json.dumps(ket)); wait_for_js(pg, f"{KET}.editor.struct().atoms.size === 4"); p, q = pair(pg)
            again = pg.evaluate(f"{KET}.getKet()"); pg.evaluate(f"k => {KET}.setMolecule(k)", again); count(pg, 2); p2, q2 = pair(pg)
            assert abs((q2[0] - p2[0]) - 3) < .03 and pg.evaluate(f"{KET}.getSmiles()") == "CO>>CN"
            tool(pg, ["select", "rectangle"]); spot = at(pg, [p2[0] + .5, p2[1]]); pg.mouse.move(*spot); pg.mouse.click(*spot); assert selected(pg) == 2
            pg.keyboard.down("Shift"); pg.mouse.click(*spot); pg.keyboard.up("Shift"); assert selected(pg) == 0
        step("a saved drawing gives the pair back, a click selects it, Shift and a click leave it out", keep)

        def caption():
            pg.evaluate(f"() => {{ {KET}.editor.selection(null); }}")
            pg.evaluate("document.querySelector('[data-draw-tool=captions]').click()")
            pg.fill("#draw-scheme-dialog [name=above]", "3 steps"); pg.click("#draw-scheme-dialog [type=submit]")
            wait_for_js(pg, f"{KET}.editor.struct().texts.size === 1"); p, q = pair(pg)
            x = pg.evaluate(f"(() => {{ const t = [...{KET}.editor.struct().texts.values()][0].pos.map(p => p.x); return (Math.min(...t) + Math.max(...t)) / 2; }})()")
            assert abs(x - (p[0] + q[0]) / 2) < .35, (x, p, q)
        step("the text above goes over the middle of the pair", caption)

        def delta():
            pg.evaluate("() => { const b = document.querySelector('#lb-a'); b.checked = true; b.dispatchEvent(new Event('change', { bubbles: true })); }")
            wait_for_js(pg, f"([...{KET}.editor.render.paper.canvas.querySelectorAll('#mzlab-labels text')].filter(t => t.textContent.includes('Δm')).length === 1)", 30000)
        step("one mass difference for the pair", delta)
        pg.screenshot(path="/tmp/steps.png")
        for s in steps: print(s)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
for s in steps: print(s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
