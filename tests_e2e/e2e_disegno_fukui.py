"""The Reactivity tab of Draw (mzlab/web/disegno-fukui.js) in the built site, with the real modules `molkit` and `chem`: a drawn molecule gives its picture, the scale and the
highest atoms; index and view change without a new run; PNG, SVG, CSV and copy hold what the page shows; water, the user's 3D file, a flat file, cancel, an ion, a large molecule
and an empty canvas; the tab fits the side panel at desktop and tablet widths. Run from the repo root: python3 tests_e2e/e2e_disegno_fukui.py"""
# covers: mzlab/web/disegno-fukui.js, mzlab/web/disegno-fukui-map.js, mzlab/web/lang/en/draw-fukui.js, mzlab/web/disegno-riepilogo.js, mzlab/web/disegno-riquadri.js
# covers: mzlab/web/disegno-fukui-3d.js, mzlab/web/disegno-fukui-volume.js
import math, os, struct, sys, tempfile
from pathlib import Path
from lib import ROOT, Run, free_port, sync_playwright, wait_for_js, Steps

if not (ROOT / "site" / "static" / "wasm-feat" / "chem").is_dir():
    print("SKIP the built site with wasm-feat/chem is needed"); sys.exit(0)
WATER = "w\n  x\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.1193 O   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000    0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000   -0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0\n  1  3  1  0\nM  END\n"
FLAT = WATER.replace("0.1193", "0.0000").replace("-0.4770", " 0.0000")
step = steps = Steps()

DONE = "!document.querySelector('#fk-out').hidden"
tmp = Path(tempfile.mkdtemp(prefix="fukui_tab_"))
(tmp / "w.sdf").write_text(WATER, encoding="utf-8"); (tmp / "flat.sdf").write_text(FLAT, encoding="utf-8")


def open_draw(pg):
    pg.click("#nav [data-v=draw]")
    wait_for_js(pg, "window.TPDraw?.ready() && document.querySelector('#chk-card .rq-tg')", 60000)
    if pg.viewport_size["width"] <= 1024: wait_for_js(pg, "document.querySelector('#v-draw').classList.contains('noside')")
    if pg.evaluate("document.querySelector('#v-draw').classList.contains('noside')"): pg.click("#sb-toggle")


def draw(pg, smiles, formula):
    pg.evaluate("s => { TPDraw.load(s); }", smiles)
    wait_for_js(pg, f"document.querySelector('#ds-formula').textContent === '{formula}'", 60000)


def top_atoms(pg): return pg.locator("#fk-high tr").all_inner_texts()


def show_volume(pg):
    pg.check("input[name=fk-mode][value=volume]")
    wait_for_js(pg, "document.querySelector('#fk-pic > svg')?.textContent.includes('e/Å³')", 120000)
    assert pg.is_visible("#fk-reset") and pg.locator("#fk-pic svg path").count()
    legend = pg.locator("#fk-pic > svg").text_content()
    assert "−" in pg.inner_text("#fk-low") and "+" in legend and legend.count("e/Å³") in (1, 2)
    assert pg.is_visible(".fk-scale") and "Å" not in pg.inner_text("#fk-top"), "the balls have the scale of the atom values"
    labels = [x for x in pg.locator("#fk-pic svg text").all_text_contents() if x[-1:] in "0123456789"]
    assert 1 <= len(labels) <= 3, ("only the highest atoms are named", labels)


def download(pg, kind):
    with pg.expect_download() as d: pg.click(f"[data-fk={kind}]")
    return d.value.suggested_filename, Path(d.value.path()).read_bytes()


with sync_playwright() as pw:
    run = Run(port=free_port(), wd=str(tmp / "wd"))
    try:
        pg = run.page(pw, draw_cards=True, viewport={"width": 1440, "height": 900})
        open_draw(pg)
        def empty():
            pg.click("#draw-reactivity")
            assert pg.is_visible("#fk-grp") and "Draw one molecule" in pg.inner_text("#fk-state") and not pg.is_visible("#fk-out")
        step("an empty canvas asks for a molecule", empty)
        def drawn():
            draw(pg, "Oc1ccccc1", "C6H6O"); wait_for_js(pg, DONE, 120000)
            assert pg.locator("#fk-pic image").count() == 0 and pg.is_checked("input[name=fk-mode][value=atoms]"), "atom values open first"
            assert pg.locator("#fk-pic circle").count() == 7
            names = pg.locator("#fk-pic text").all_text_contents()
            assert "O1 0.16" in names and "H" in names, ("the first site is named in the picture, OH is one group", names)
            assert pg.locator("#fk-pic circle title").count() == 7, "every atom answers the pointer with its value"
            assert len(top_atoms(pg)) == 3 and top_atoms(pg)[0].startswith("O1"), top_atoms(pg)
            assert "GFN2-xTB, gas phase" in pg.inner_text("#fk-meta") and "3D shape made by mzLab" in pg.inner_text("#fk-meta")
            if os.environ.get("FUKUI_SHOT"): pg.screenshot(path=os.environ["FUKUI_SHOT"])
            pg.check("input[name=fk-mode][value=density]", force=True)
            assert pg.locator("#fk-pic image").count() == 1
            assert pg.inner_text("#fk-top").endswith("e/\u00C5\u00B2") and pg.inner_text("#fk-low").startswith("\u2212")
        step("a molecule drawn while the tab is open is computed by itself: picture, scale, highest atoms, method", drawn)
        def mapping():
            assert pg.evaluate("""async () => {
                const {layoutAtoms, fukuiCsv} = await import('/static/disegno-fukui.js');
                const atoms = [...'HCCOCCCCC'].map((el, i) => ({
                    i, el, x:i, y:i*0.00001, z:i/2, q:0, f_minus:-i, f_plus:i, f_zero:0
                }));
                const bonds = [[0,3],[3,1],[1,2],[2,4],[4,5],[5,6],[6,7],[7,8],[8,5]].map(pair => [...pair,1]);
                const v = {atoms,bonds,energy_eh:[0,0,0]}, before = fukuiCsv(v), flat = await layoutAtoms(v);
                if (!flat || before !== fukuiCsv(v) || !flat.atoms.some(a => Math.abs(a.y) > 0.1)) return false;
                for (const [i,a] of flat.atoms.entries()) {
                    if (a.i !== i || a.el !== atoms[i].el || a.f_minus !== -i || a.f_plus !== i || a.f_zero !== 0) return false;
                }
                return await layoutAtoms({...v, atoms:atoms.slice().reverse()}) === null;
            }""")
        step("2D ring and chain retain signed values, explicit H and original CSV, reject inconsistent indices", mapping)
        def switch():
            pg.evaluate("window.__w = 0; const P = Worker.prototype.postMessage; Worker.prototype.postMessage = function (m, ...a) { if (m && m.source) window.__w++; return P.call(this, m, ...a); }; 0")
            image, atoms, name = pg.locator("#fk-pic image").get_attribute("href"), top_atoms(pg), pg.inner_text("#fk-name")
            pg.check("input[name=fk-index][value=f_plus]", force=True)
            assert pg.locator("#fk-pic image").get_attribute("href") != image and top_atoms(pg) != atoms and pg.inner_text("#fk-name") != name
            pg.check("input[name=fk-mode][value=atoms]", force=True)
            assert pg.locator("#fk-pic image").count() == 0 and pg.locator("#fk-pic circle").count() == 7, "one disc for each heavy atom"
            assert pg.evaluate("window.__w") == 0, "a switch asks the engine nothing"
            pg.focus("input[name=fk-index][value=f_plus]"); pg.keyboard.press("ArrowLeft")
            assert pg.is_checked("input[name=fk-index][value=f_minus]") and top_atoms(pg) == atoms
        step("index and view change at once, with the keyboard too, without a new run", switch)
        def files():
            name, svg = download(pg, "svg"); svg = svg.decode()
            assert name == "fukui-f-minus-atoms.svg" and "<svg" in svg and "GFN2-xTB" in svg and "Likely sites for an electrophile" in svg, (name, svg[:300])
            pg.check("input[name=fk-mode][value=density]", force=True)
            assert b", Density" in download(pg, "svg")[1]
            name, png = download(pg, "png")
            assert name == "fukui-f-minus-density.png" and png[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack(">I", png[16:20])[0] >= 1900, (name, len(png))
            if os.environ.get("FUKUI_PNG"): Path(os.environ["FUKUI_PNG"]).write_bytes(png)
            colours = pg.evaluate("""async b64 => { const i = new Image(); i.src = "data:image/png;base64," + b64; await i.decode(); const c = document.createElement("canvas"); c.width = i.width; c.height = i.height;
                const g = c.getContext("2d"); g.drawImage(i, 0, 0); const d = g.getImageData(0, 0, c.width, c.height * .8).data; let n = 0; for (let k = 0; k < d.length; k += 4) if (d[k] - d[k + 2] > 60) n++; return n; }""", __import__("base64").b64encode(png).decode())
            assert colours > 2000, f"the density is missing in the exported picture ({colours} coloured pixels)"
            name, csv = download(pg, "csv"); lines = csv.decode().splitlines()
            assert name == "fukui-indices.csv" and lines[0].startswith("# mzLab fukui-view/1; GFN2-xTB") and lines[1].startswith("atom,element,f_minus,f_plus,f_zero"), lines[:2]
            rows = [r.split(",") for r in lines[2:]]
            assert len(rows) == 13, "every atom, hydrogens included"
            for k in (2, 3, 4): assert abs(sum(float(r[k]) for r in rows) - 1) < 1e-3, k
        step("PNG, SVG and CSV hold the picture, the method and every atom", files)
        def copy():
            pg.evaluate("window.__c = null; navigator.clipboard.write = async items => { const b = await items[0].getType('image/png'); window.__c = [b.type, b.size]; }; 0")
            pg.click("#fk-copy"); wait_for_js(pg, "window.__c", 20000)
            kind, size = pg.evaluate("window.__c"); assert kind == "image/png" and size > 5000, (kind, size)
        step("Copy image puts a PNG on the clipboard", copy)
        def signed_planes():
            assert pg.evaluate("""async () => {
                const {surface} = await import('/static/disegno-fukui-volume.js');
                const v = {map:{nx:7, ny:5}};
                if (surface(v, 'f_plus') !== null) return false;
                // A linear field along x puts each signed plane at an exact position in the atom frame.
                v.volume = {unit:'e/A3', n:[7,5,4], origin:[-1,4,2], step:0.25, axes:[[1,0,0],[0,1,0],[0,0,1]],
                    f_plus:Array.from({length:140}, (_,i) => (i%7-3)*0.01), f_minus:Array(140).fill(0)};
                for (const [index,slope] of [['f_plus',0.01],['f_zero',0.005]]) {
                    const mesh = surface(v, index);
                    if (!mesh || !(mesh.level > 0)) return false;
                    for (const [points,sign] of [[mesh.positive,1],[mesh.negative,-1]]) {
                        const x = -1 + (3 + sign*mesh.level/slope)*0.25;
                        if (!points.length || !points.every((p,i) => i%3 || Math.abs(p-x)<1e-6)) return false;
                    }
                }
                return true;
            }""")
        def labels():
            """A long flexible chain, turned: labels never cover each other, a value or a ball."""
            pg.check("input[name=fk-mode][value=atoms]", force=True)
            draw(pg, "CC(C)NCC(O)COc1ccc(CC(N)=O)cc1", "C14H22N2O3"); wait_for_js(pg, DONE + " && document.querySelectorAll('#fk-pic circle').length === 19", 120000)
            clash = """() => { const r = [...document.querySelectorAll('#fk-pic svg text')].filter(t => /\\d\\.\\d\\d$/.test(t.textContent)).map(t => t.getBoundingClientRect());
                return r.length < 3 || r.some((a, i) => r.slice(i + 1).some(b => a.left < b.right - 1 && b.left < a.right - 1 && a.top + 3 < b.bottom - 3 && b.top + 3 < a.bottom - 3)); }"""
            for index in ("f_plus", "f_zero", "f_minus"):
                pg.check(f"input[name=fk-index][value={index}]", force=True); assert not pg.evaluate(clash), index
            show_volume(pg); pg.focus("#fk-pic")
            for _ in range(8):
                pg.keyboard.press("ArrowRight"); pg.wait_for_timeout(50); assert not pg.evaluate(clash), "3D"
            pg.check("input[name=fk-mode][value=atoms]", force=True)
            draw(pg, "Oc1ccccc1", "C6H6O"); wait_for_js(pg, DONE + " && document.querySelectorAll('#fk-pic circle').length === 7", 120000); pg.check("input[name=fk-mode][value=density]", force=True)
        step("the names of the highest atoms stay apart, flat and turned", labels)
        step("legacy projections cannot become surfaces; signed planes and their radical mean use the grid coordinates", signed_planes)
        def volume():
            csv = download(pg, "csv")[1]
            runs = pg.evaluate("window.__w")
            show_volume(pg)
            assert pg.evaluate("window.__w") == runs + 1, "request the 3D field only on demand"
            assert pg.is_checked("input[name=fk-index][value=f_minus]")
            pg.evaluate("""() => {
                window.__shape = () => Array.from(document.querySelectorAll('#fk-pic svg path'), p => p.getAttribute('d')).join('|');
                window.__initial = window.__shape();
            }""")
            pg.focus("#fk-pic")
            pg.keyboard.press("ArrowRight")
            wait_for_js(pg, "window.__shape() && window.__shape() !== window.__initial")
            pg.keyboard.press("Home")
            wait_for_js(pg, "window.__shape() === window.__initial")
            for control in ("#fk-zoom-in", "#fk-zoom-out"):
                pg.click(control)
                wait_for_js(pg, "window.__shape() && window.__shape() !== window.__initial")
                pg.click("#fk-reset")
                wait_for_js(pg, "window.__shape() === window.__initial")
            name, svg = download(pg, "svg")
            assert name == "fukui-f-minus-volume.svg" and b"<path" in svg and "e/Å³" in svg.decode() and b"GFN2-xTB" in svg
            name, png = download(pg, "png")
            assert name == "fukui-f-minus-volume.png" and png.startswith(b"\x89PNG\r\n\x1a\n")
            for index in ("f_plus", "f_zero", "f_minus"):
                pg.evaluate("window.__previous = window.__shape(); 0")
                pg.check(f"input[name=fk-index][value={index}]", force=True)
                wait_for_js(pg, "document.querySelector('#fk-pic svg path') && window.__shape() !== window.__previous")
            assert download(pg, "csv")[1] == csv
            pg.check("input[name=fk-mode][value=atoms]", force=True)
            assert pg.locator("#fk-pic circle").count() == 7 and not pg.is_visible("#fk-reset")
            show_volume(pg)
            assert pg.evaluate("window.__w") == runs + 1, "rotation, zoom, indices and views reuse the computed field"
            pg.check("input[name=fk-mode][value=density]", force=True)
            assert pg.inner_text("#fk-top").endswith("e/Å²") and pg.is_visible(".fk-scale")
        step("3D rotation, zoom, reset, exports and local switches preserve the drawing's CSV and projected view", volume)
        def water():
            before = top_atoms(pg)
            pg.click("#fk-water"); wait_for_js(pg, DONE + " && document.querySelector('#fk-meta').textContent.includes('implicit water')", 120000)
            assert top_atoms(pg) != before and pg.inner_text("#fk-water") == "Use gas phase"
            pg.click("#fk-water"); wait_for_js(pg, DONE, 20000); assert top_atoms(pg) == before
        step("water changes the numbers, back to gas gives the first ones", water)
        def own():
            pg.set_input_files("#fk-file", str(tmp / "w.sdf")); wait_for_js(pg, DONE + " && document.querySelector('#fk-meta').textContent.includes('w.sdf')", 120000)
            assert len(top_atoms(pg)) == 1 and top_atoms(pg)[0].startswith("O1"), top_atoms(pg)
            assert "not stable" not in pg.inner_text("#fk-meta")
            original = download(pg, "csv")[1]
            show_volume(pg)
            assert download(pg, "csv")[1] == original, "3D keeps the supplied coordinates"
            pg.check("input[name=fk-mode][value=atoms]", force=True)
            assert download(pg, "csv")[1] == original
            # The engine rotates the file before projection. Check all three invariant distances.
            xyz = [list(map(float, row.split(",")[-3:])) for row in original.decode().splitlines()[2:]]
            source = [list(map(float, row.split()[:3])) for row in WATER.splitlines()[4:7]]
            for a, b in ((0, 1), (0, 2), (1, 2)):
                assert abs(math.dist(xyz[a], xyz[b]) - math.dist(source[a], source[b])) < 0.0002
            pg.check("input[name=fk-mode][value=density]", force=True)
            pg.check("input[name=fk-index][value=f_plus]", force=True); assert "not stable" in pg.inner_text("#fk-meta"), "water does not hold one more electron"
            pg.check("input[name=fk-index][value=f_minus]", force=True)
            pg.set_input_files("#fk-file", str(tmp / "flat.sdf")); wait_for_js(pg, "document.querySelector('#fk-state').classList.contains('bad')", 60000)
            assert "3D" in pg.inner_text("#fk-state") and not pg.is_visible("#fk-out"), "a refused file leaves no number"
            pg.click("#fk-own"); wait_for_js(pg, DONE, 60000); assert top_atoms(pg)[0].startswith("O1") and len(top_atoms(pg)) == 3
        step("the 3D file of the user takes the place of the drawing, a flat one is refused, and back", own)
        def ion():
            draw(pg, "CC(=O)[O-]", "C2H3O2\u2212"); wait_for_js(pg, "document.querySelector('#fk-state').classList.contains('bad')", 60000)
            assert not pg.is_visible("#fk-out") and "error." not in pg.inner_text("#fk-state"), pg.inner_text("#fk-state")
        step("an ion is refused in words", ion)
        def large():
            draw(pg, "C" * 50, "C50H102"); wait_for_js(pg, "!document.querySelector('#fk-run').hidden", 20000)
            assert "large" in pg.inner_text("#fk-state")
            pg.click("#fk-run"); pg.wait_for_selector("#fk-cancel", state="visible"); pg.click("#fk-cancel")
            assert pg.is_visible("#fk-run") and not pg.is_visible("#fk-cancel") and not pg.is_visible("#fk-out"), pg.inner_text("#fk-state")
        step("a large molecule waits for Calculate, and Cancel stops it", large)
        def leave():
            draw(pg, "CCO", "C2H6O"); wait_for_js(pg, DONE, 120000); first = top_atoms(pg)
            pg.click("#draw-structure"); draw(pg, "CCN", "C2H7N")
            assert not pg.is_visible("#fk-grp")
            pg.click("#draw-reactivity"); wait_for_js(pg, DONE + " && document.querySelector('#fk-high').textContent.startsWith('N3')", 120000)
            assert top_atoms(pg) != first and len(top_atoms(pg)) == 3, top_atoms(pg)
        step("the tab follows the molecule that was drawn while it was closed", leave)
        assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
    finally:
        run.close()
    for w, hgt in ((1280, 800), (1024, 768), (768, 1024)):
        run = Run(port=free_port(), wd=str(tmp / f"wd{w}"))
        try:
            touch = w <= 1024
            pg = run.page(pw, draw_cards=True, touch=touch, viewport={"width": w, "height": hgt})
            if touch: pg.evaluate("document.documentElement.dataset.theme = 'dark'")
            def fits():
                open_draw(pg); draw(pg, "Oc1ccccc1", "C6H6O")
                (pg.tap if touch else pg.click)("#draw-reactivity"); wait_for_js(pg, DONE, 120000)
                assert pg.locator("input[value=atoms] + span").first.inner_text() == "2D"
                assert pg.evaluate("['#draw-sections', '#fk-grp', '#v-draw aside'].every(s => { const e = document.querySelector(s); return e.scrollWidth <= e.clientWidth + 1; })"), "something is cut or scrolls sideways"
                box = pg.locator("#fk-pic svg").bounding_box(); assert box["width"] >= 230, box
                low = 42 if touch and pg.evaluate("matchMedia('(pointer:coarse)').matches") else 32
                for s in ("#fk-copy", "[data-fk=csv]", ".fk-seg label"): assert pg.locator(s).first.bounding_box()["height"] >= low, s
                parts = pg.locator(".fk-seg").first.locator("span").evaluate_all("s => s.map(x => Math.round(x.getBoundingClientRect().width))")
                assert max(parts) - min(parts) <= 2 and min(parts) > 60, parts
            step(f"the tab fits the side panel at {w} x {hgt}", fits)
            def zoom():
                pg.evaluate("document.body.style.zoom = '125%'")
                pg.focus("input[name=fk-index][value=f_minus]"); pg.keyboard.press("ArrowRight"); pg.keyboard.press("ArrowRight")
                assert pg.is_checked("input[name=fk-index][value=f_zero]")
                assert pg.evaluate("document.querySelector('#fk-grp').scrollWidth <= document.querySelector('#fk-grp').clientWidth + 1")
            step(f"zoom and keyboard at {w}", zoom)
            if touch:
                def tablet_volume():
                    show_volume(pg)
                    assert pg.is_checked("input[name=fk-index][value=f_zero]")
                    assert pg.evaluate("document.querySelector('#fk-grp').scrollWidth <= document.querySelector('#fk-grp').clientWidth + 1")
                    for control in ("#fk-zoom-in", "#fk-zoom-out", "#fk-reset"):
                        assert pg.locator(control).bounding_box()["height"] >= 24, control
                        pg.tap(control)
                step(f"the dark 3D view retains the radical index and touch controls at {w} with zoom", tablet_volume)
            assert not [e for e in run.errs if e[0] == "pageerror"], run.errs
        finally:
            run.close()
for s in steps: print(s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
