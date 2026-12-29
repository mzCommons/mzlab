"""Draw: the open end of a chain (a dashed bond that ends on a bare C or "*") has no label on the canvas, in the SVG and in the PNG, is "*" in the SMILES and the MOL, gives no formula of a
closed molecule, and the .ket keeps the drawing as it was. Needs the site with the drawing engine .wasm (wasm-feat/molkit). Run from the repo root: python3 tests_e2e/e2e_draw_open_ends.py"""
# covers: mzlab/web/disegno-open-ends.js, mzlab/web/disegno-indigo.js, mzlab/web/disegno-molfile.js, mzlab/web/disegno-etichette.js, mzlab/web/draw.js
import json, re, sys, tempfile
from pathlib import Path
from lib import Run, Steps, export_click, free_port, sync_playwright, wait_for_js

step = steps = Steps()
KET = "document.querySelector('#kframe').contentWindow.ketcher"
XY = [(0, 0), (.87, .5), (1.73, 0), (2.6, .5), (1.73, -1)]


def ket(labels, bonds):
    atoms = [{"label": x, "location": [*XY[i], 0]} for i, x in enumerate(labels)]
    return json.dumps({"ket_version": "2.0.0", "root": {"nodes": [{"$ref": "mol0"}]}, "mol0": {"type": "molecule", "atoms": atoms, "bonds": [{"type": t, "atoms": [a, b]} for a, b, t in bonds]}})


CHAIN = [(0, 1, 8), (1, 2, 1), (2, 3, 8)]
# name: drawing, letters on the canvas, SMILES, dashed lines and glyphs of the SVG
CASES = {"C": (ket("CCCC", CHAIN), "", "*CC*", 2, 0), "star": (ket("*CC*", CHAIN), "", "*CC*", 2, 0), "amide": (ket("CNCCO", [*CHAIN, (2, 4, 2)]), "NO", "*NC(=O)*", 2, 3),
         "starred single": (ket("*CC*", [(0, 1, 1), (1, 2, 1), (2, 3, 1)]), "**", "*CC*", 0, 2)}


def show(pg, k, atoms):
    pg.evaluate(f"k => {KET}.setMolecule(k)", k)
    wait_for_js(pg, f"{KET}.editor.struct().atoms.size === {atoms}", 30000)


def save(pg, fmt):
    with pg.expect_download() as d: export_click(pg, fmt)
    return Path(d.value.path()).read_bytes()


letters = lambda pg: pg.evaluate(f"[...{KET}.editor.render.paper.canvas.querySelectorAll('text')].filter(t => !t.closest('#mzlab-labels, #qqq-labels')).map(t => t.textContent).join('')")
label = lambda pg: pg.evaluate(f"[...{KET}.editor.render.paper.canvas.querySelectorAll('#mzlab-labels text, #qqq-labels text')].map(t => t.textContent).join(' ')")

with sync_playwright() as pw:
    run = Run(port=free_port(), wd=tempfile.mkdtemp(prefix="draw_ends_"))
    try:
        pg = run.page(pw, draw_cards=True, viewport={"width": 1280, "height": 800})
        pg.click("#nav [data-v=draw]"); wait_for_js(pg, "window.TPDraw?.ready()", 60000)
        pg.evaluate("() => { const b = document.querySelector('#lb-f'); b.checked = true; b.dispatchEvent(new Event('change', { bubbles: true })); }")
        def closed():
            show(pg, ket("CCC", [(0, 1, 1), (1, 2, 1)]), 3); wait_for_js(pg, "document.querySelector('#ds-formula').textContent === 'C3H8'", 30000)
            assert "C3H8" in label(pg) and letters(pg).count("C") == 2, (label(pg), letters(pg))
        step("a closed molecule keeps its end labels and its formula", closed)
        def each():
            for name, (k, want, smiles, dashed, glyphs) in CASES.items():
                show(pg, k, len(json.loads(k)["mol0"]["atoms"])); before = pg.evaluate(f"{KET}.getKet()")
                assert letters(pg) == want, (name, letters(pg))
                assert pg.evaluate("TPDraw.smiles()") == smiles, (name, pg.evaluate("TPDraw.smiles()"))
                svg = save(pg, "svg").decode()
                assert (svg.count("stroke-dasharray"), svg.count("<use")) == (dashed, glyphs), (name, svg.count("stroke-dasharray"), svg.count("<use"))
                assert not label(pg) and pg.evaluate("document.querySelector('#draw-summary').hidden"), (name, label(pg))
                assert json.loads(save(pg, "ket")) == json.loads(before), name
        step("an open end has no label on the canvas and in the SVG, is * in the SMILES, and the .ket does not change", each)
        def files():
            show(pg, CASES["C"][0], 4)
            png = save(pg, "png"); assert png[:8] == b"\x89PNG\r\n\x1a\n" and len(png) > 1000, len(png)
            mol = save(pg, "mol").decode(); assert len(re.findall(r"M  V30 \d+ \* ", mol)) == 2 and len(re.findall(r"M  V30 \d+ C ", mol)) == 2, mol
        step("PNG and MOL", files)
        def edited():
            show(pg, ket("CC", [(0, 1, 8)]), 2); assert letters(pg).count("C") == 2, "a dashed bond on its own is no chain: both atoms stay labelled"
            show(pg, ket("CCC", [(0, 1, 1), (1, 2, 1)]), 3); assert letters(pg).count("C") == 2, letters(pg)
            x, y = pg.evaluate(f"""() => {{ const e = {KET}.editor, r = e.render, o = r.page2obj({{ clientX: 0, clientY: 0 }}), q = r.page2obj({{ clientX: 100, clientY: 100 }}), a = e.struct().atoms.get(2).pp, f = document.querySelector('#kframe').getBoundingClientRect();
                e.tool('bond', {{ type: 8, stereo: 0 }}); return [f.left + (a.x - o.x) * 100 / (q.x - o.x), f.top + (a.y - o.y) * 100 / (q.y - o.y)]; }}""")
            pg.mouse.move(x, y); pg.mouse.click(x, y)
            wait_for_js(pg, f"{KET}.editor.struct().atoms.size === 4", 10000)
            assert [b["type"] for b in json.loads(pg.evaluate(f"{KET}.getKet()"))["mol0"]["bonds"]].count(8) == 1
            assert letters(pg).count("C") == 1, letters(pg)
            pg.evaluate(f"{KET}.editor.undo()"); wait_for_js(pg, f"{KET}.editor.struct().atoms.size === 3", 10000)
            assert letters(pg).count("C") == 2, letters(pg)
        step("a dashed bond drawn by hand opens the chain, undo closes it; a dashed bond alone keeps its labels", edited)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
for s in steps: print(s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
