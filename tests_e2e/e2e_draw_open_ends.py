"""Draw: the open end of a chain (a dashed bond that ends on a bare C or "*") has no label on the canvas, in the SVG and in the PNG, is "*" in the SMILES and the MOL, gets the formula of its
repeat unit and never the one of a closed molecule, and the .ket keeps the drawing as it was. Needs the site with the drawing engine .wasm (wasm-feat/molkit). Run from the repo root: python3 tests_e2e/e2e_draw_open_ends.py"""
# covers: mzlab/web/disegno-chains.js, mzlab/web/disegno-tavolozza.js, mzlab/web/disegno-open-ends.js, mzlab/web/disegno-indigo.js, mzlab/web/disegno-molfile.js, mzlab/web/disegno-etichette.js, mzlab/web/draw.js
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
# name: drawing, letters on the canvas, SMILES, dashed lines and glyphs of the SVG, label
CASES = {"C": (ket("CCCC", CHAIN), "", "*CC*", 2, 0, "(C2H4)n"), "star": (ket("*CC*", CHAIN), "", "*CC*", 2, 0, "(C2H4)n"), "amide": (ket("CNCCO", [*CHAIN, (2, 4, 2)]), "HNO", "*NC(=O)*", 2, 3, "(CHNO)n"),
         "starred single": (ket("*CC*", [(0, 1, 1), (1, 2, 1), (2, 3, 1)]), "**", "*CC*", 0, 2, "(C2H4)n"),
         "one end": (ket("CCC", [(0, 1, 8), (1, 2, 1)]), "CH3", "*CC", 1, 3, "")}
# button of the palette: formula of the repeat unit, SMILES
CHAINS = {"PE": ("(C2H4)n", "*CC*"), "PP": ("(C3H6)n", "*CC(C)*"), "PVC": ("(C2H3Cl)n", "*CC(Cl)*"), "PS": ("(C8H8)n", None), "PET": ("(C10H8O4)n", None)}


def show(pg, k, atoms):
    pg.evaluate(f"k => {KET}.setMolecule(k)", k)
    wait_for_js(pg, f"{KET}.editor.struct().atoms.size === {atoms}", 30000)


def save(pg, fmt):
    with pg.expect_download() as d: export_click(pg, fmt)
    return Path(d.value.path()).read_bytes()


letters = lambda pg: pg.evaluate(f"[...{KET}.editor.render.paper.canvas.querySelectorAll('text')].filter(t => !t.closest('#mzlab-labels, #qqq-labels')).map(t => t.textContent).join('')")
LABEL = f"[...{KET}.editor.render.paper.canvas.querySelectorAll('#mzlab-labels text, #qqq-labels text')].map(t => t.textContent).join(' ')"
label = lambda pg: pg.evaluate(LABEL)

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
            for name, (k, want, smiles, dashed, glyphs, unit) in CASES.items():
                show(pg, k, len(json.loads(k)["mol0"]["atoms"])); before = pg.evaluate(f"{KET}.getKet()")
                assert sorted(letters(pg)) == sorted(want), (name, letters(pg))
                assert pg.evaluate("TPDraw.smiles()") == smiles, (name, pg.evaluate("TPDraw.smiles()"))
                svg = save(pg, "svg").decode()
                assert (svg.count("stroke-dasharray"), svg.count("<use")) == (dashed, glyphs), (name, svg.count("stroke-dasharray"), svg.count("<use"))
                wait_for_js(pg, f"{KET}.editor.struct() && {LABEL}.startsWith({json.dumps(unit)}) && !!{LABEL} === {json.dumps(bool(unit))}", 10000)
                assert ("(" in svg and "repeat unit" in svg) == bool(unit), name
                assert pg.evaluate("document.querySelector('#draw-summary').hidden"), (name, label(pg))
                assert json.loads(save(pg, "ket")) == json.loads(before), name
        step("an open end has no label on the canvas and in the SVG, is * in the SMILES, and the .ket does not change", each)
        def files():
            show(pg, CASES["C"][0], 4)
            png = save(pg, "png"); assert png[:8] == b"\x89PNG\r\n\x1a\n" and len(png) > 1000, len(png)
            mol = save(pg, "mol").decode(); assert len(re.findall(r"M  V30 \d+ \* ", mol)) == 2 and len(re.findall(r"M  V30 \d+ C ", mol)) == 2, mol
        step("PNG and MOL", files)
        def chains():
            for i, (name, (unit, smiles)) in enumerate(CHAINS.items()):
                pg.evaluate(f"{KET}.setMolecule('')"); wait_for_js(pg, f"{KET}.editor.struct().isBlank()", 10000)
                bar = pg.frame_locator("#kframe").locator("[data-palette='draw.palette.groups']"); bar.click(button="right")
                pg.frame_locator("#kframe").get_by_role("menuitem", name=re.compile(rf"\({name}\)")).click()
                wait_for_js(pg, f"{LABEL}.startsWith({json.dumps(unit)})", 20000)
                assert "*" not in letters(pg), (name, letters(pg))
                got = pg.evaluate("TPDraw.smiles()"); assert got.count("*") == 2 and smiles in (None, got), (name, got)
                box = pg.evaluate(f"(() => {{ const r = {KET}.editor.render, b = r.paper.canvas.querySelector('[data-testid=bond]').getBoundingClientRect(); return [b.left, b.right, r.clientArea.clientWidth]; }})()")
                assert box[0] > 0 and box[1] < box[2], (name, box)
            pg.evaluate(f"{KET}.setMolecule('CCO')"); wait_for_js(pg, f"{KET}.editor.struct().atoms.size === 3", 10000)
            bar.click(button="right"); assert bar.get_attribute("aria-expanded") == "true" and pg.evaluate("document.querySelector('#ctx').hidden"), "with a drawing on the page the button still opens its own menu"
            pg.frame_locator("#kframe").get_by_role("menuitem", name=re.compile(r"\(PET\)")).click(); wait_for_js(pg, f"{KET}.editor.struct().atoms.size === 19", 20000)
            pg.evaluate(f"{KET}.editor.undo()"); wait_for_js(pg, f"{KET}.editor.struct().atoms.size === 3", 10000)
        step("the polymers of the palette: two open ends, the repeat unit, one step of the history beside the drawing", chains)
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
