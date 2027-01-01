"""Disegno, chemistry of the selection: the SMILES of selected atoms keeps isotopes ([13CH4], [2H]), radicals and stereo (@/@@ of L-alanine, as the canvas SMILES),
because the piece molfile carries M  ISO, M  RAD, wedge/hash bonds and atom parity. The labels under the structures and above the arrows come from the engine
(`label/1`): isotopes, every element (Pt), «nominal mass»/«exact mass», «isotopologue» across an arrow, the copied formula of a dianion in brackets.
A molecule with more than 8 labelled or charged atoms keeps all of them when it enters the editor as a V2000 molfile (Quick draw, a dropped or a pasted file): V2000 goes on to a second `M  ISO`/`M  CHG`
line after 8 entries and Ketcher reads only the first, so 13C16 palmitic acid drew as 13C8; `open/1` joins the lines.
Run from the repo root after tools/build_site.py and tools/build_feat_wasm.sh site/static."""
# covers: mzlab/web/disegno-molfile.js, mzlab/web/disegno-etichette.js, mzlab/web/draw.js, mzlab/web/disegno-file.js, mzlab/web/disegno-cerca.js
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8994, wd="/tmp/wd_disegno_chimica")
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        OPEN = """(()=>{const d=document.querySelector('#kframe').contentDocument;d.body.dispatchEvent(new d.defaultView.MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:200,clientY:200}))})()"""
        def selection_smiles(mol, want):                                # draw, select every atom, open the right-click menu and wait for the SMILES of «SMILES (…)» to match `want` (a JS test on s)
            pg.evaluate(f"{KJ}.setMolecule({json.dumps(mol)})")
            pg.evaluate(f"(() => {{ const K = {KJ}; K.editor.selection({{ atoms: [...K.editor.struct().atoms.keys()] }}); }})()")
            get = "(() => { const m = document.querySelector('#ctx'), r = m && !m.hidden && m.querySelector('[data-row=copy-smiles]'), x = r && /^SMILES \\((.*)\\)$/.exec(r.textContent.trim()); return x ? x[1] : ''; })()"
            for _ in range(40):                                         # under load Ketcher may need a moment before the menu answers
                pg.evaluate("document.querySelector('#ctx').hidden = true"); pg.evaluate(OPEN)
                try: pg.wait_for_function("(() => { const s = " + get + "; return s && (" + want + "); })()", timeout=1500); break
                except Exception: pass
            else: raise AssertionError(pg.inner_text("#ctx"))
            s = pg.evaluate(get); pg.keyboard.press("Escape"); return s
        def ala():
            pg.evaluate(f"{KJ}.setMolecule('C[C@H](N)C(=O)O')"); canvas = pg.evaluate(f"{KJ}.getSmiles()").split(" ")[0]
            assert "@" in canvas, canvas
            selection_smiles("C[C@H](N)C(=O)O", "s === " + json.dumps(canvas))
        step("the selection SMILES of L-alanine keeps @ (same as the canvas)", ala)
        def no_abs():                                                   # Ketcher's stereo flag is off: no «ABS» beside a molecule with absolute centres (pasted isomeric SMILES)
            pg.evaluate(f"{KJ}.setMolecule('C[C@H](N)C(=O)O.C[C@@H](O)CC')"); frames(pg, 6)
            sm = pg.evaluate(f"{KJ}.getSmiles()"); assert sm.split(" ")[0].count("[C@") == 2, sm      # both centres kept
            t = pg.evaluate(f"[...{KJ}.editor.render.paper.canvas.querySelectorAll('text')].map(t => t.textContent.trim())")
            assert "ABS" not in t, t
        step("a stereo molecule shows no ABS stereo flag", no_abs)
        step("the selection SMILES of [13CH4] keeps the isotope", lambda: selection_smiles("[13CH4]", "s === '[13CH4]'"))
        step("the selection SMILES of CD3OH keeps the three deuteria", lambda: selection_smiles("[2H]C([2H])([2H])O", "s.split('[2H]').length === 4"))
        step("the selection SMILES of trans-1,4-dimethylcyclohexane keeps both centres", lambda: selection_smiles("C[C@H]1CC[C@@H](C)CC1", "s.split('[C@').length === 3"))
        mf = "\n  test\n\n  2  1  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n    1.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0  0  0  0\nM  RAD  1   2   2\nM  END"
        step("the selection SMILES of the ethyl radical keeps the radical", lambda: selection_smiles(mf, "['C[CH2]', '[CH2]C'].includes(s)"))
        LBL = f"[...{KJ}.editor.render.paper.canvas.querySelectorAll('#mzlab-labels text')].map(t => t.textContent)"
        def labels(mol, want, dec="nominal"):                                 # draw, pick the decimals, wait for exactly these label lines
            open_labels(pg); pg.select_option("#lb-dec", dec); pg.evaluate(f"{KJ}.setMolecule({json.dumps(mol)})")
            try: pg.wait_for_function(f"JSON.stringify({LBL}) === {json.dumps(json.dumps(want, ensure_ascii=False, separators=(',', ':')))}", timeout=30000)
            except Exception: raise AssertionError(pg.evaluate(LBL))
        def methane():
            labels("[13CH4]", ["13CH4", "nominal mass 17"])
            labels("[13CH4]", ["13CH4", "exact mass 17.0347"], "4")
        step("[13CH4]: label 13CH4, nominal mass 17, exact mass 17.0347", methane)
        step("CD3OH: exact mass 35.0450", lambda: labels("[2H]C([2H])([2H])O", ["CHD3O", "exact mass 35.0450"], "4"))
        step("cisplatin: H4Cl2N2Pt 296.9399 (an element outside the old table)", lambda: labels("N[Pt](N)(Cl)Cl", ["H4Cl2N2Pt", "exact mass 296.9399"], "4"))
        def isotopologue():
            open_labels(pg); pg.check("#lb-a"); pg.select_option("#lb-dec", "0"); pg.evaluate(f"{KJ}.setMolecule('c1ccccc1>>[13cH]1ccccc1')")
            try: pg.wait_for_function(f"{LBL}.includes('+13C \u2212C isotopologue \u0394m +1')", timeout=30000)
            except Exception: raise AssertionError(pg.evaluate(LBL))
            pg.uncheck("#lb-a")
        step("benzene -> 13C-benzene: +13C -C isotopologue, Δm +1", isotopologue)
        def dianion():
            labels("[O-]C(=O)CC(=O)[O-]", ["C3H2O42\u2212", "m/z 51"])
            xy = pg.evaluate(f"(() => {{ const r = document.getElementById('kframe').getBoundingClientRect(), t = {KJ}.editor.render.paper.canvas.querySelector('#mzlab-labels text').getBoundingClientRect(); return [r.left + t.x + t.width / 2, r.top + t.y + t.height / 2]; }})()")
            pg.mouse.click(xy[0], xy[1], button="right"); pg.wait_for_function("!document.getElementById('ctx').hidden", timeout=10000)
            t = pg.inner_text("#ctx"); pg.keyboard.press("Escape")
            assert "([C3H2O4]2-)" in t, t
        step("malonate: the copied formula is [C3H2O4]2-", dianion)
        PALMITIC = "[13CH3]" + "[13CH2]" * 14 + "[13C](=O)O"       # all sixteen carbons labelled
        SALT = "O=C([O-])CN(CCN(CC(=O)[O-])CC(=O)[O-])CCN(CC(=O)[O-])CC(=O)[O-].[Ca+2].[Na+].[Na+].[Na+]"     # nine charged atoms
        TEN = "\n  t\n\n 10  9  0  0  0  0  0  0  0  0999 V2000\n" + "".join(f"{i:10.4f}{0:10.4f}{0:10.4f} C   0  0  0  0  0  0  0  0  0  0  0  0\n" for i in range(10)) \
            + "".join(f"{i:3d}{i + 1:3d}  1  0\n" for i in range(1, 10)) + "M  ISO  8" + "".join(f" {i:3d}  13" for i in range(1, 9)) + "\nM  ISO  2   9  13  10  13\nM  END\n"
        clear = lambda: (pg.evaluate(f"async () => {{ await {KJ}.setMolecule(''); }}"), wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 0", timeout=20000))
        count = lambda pred: pg.evaluate(f"() => [...{KJ}.editor.struct().atoms.values()].filter(a => {pred}).length")
        def quick_isotopes():
            clear(); pg.fill("#ex-smi", PALMITIC); pg.press("#ex-smi", "Enter")
            wait_for_js(pg, "document.getElementById('ds-formula').textContent === '13C16H32O2'", timeout=60000)
            assert pg.inner_text("#ds-mass").startswith("272"), pg.inner_text("#ds-mass")   # the page shows the nominal mass here: 264 before the fix
            assert count("a.isotope === 13") == 16
        step("Quick draw of 13C16 palmitic acid: 13C16H32O2, 272 Da (a second M  ISO line is read)", quick_isotopes)
        def quick_charges():
            clear(); pg.fill("#ex-smi", SALT); pg.press("#ex-smi", "Enter")
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 31", timeout=60000)
            assert count("!!a.charge") == 9 and count("a.charge === 2") == 1 and count("a.charge === 1") == 3
        step("Quick draw of a salt with nine charged atoms keeps all nine (a second M  CHG line)", quick_charges)
        def dropped():
            clear(); pg.evaluate("async t => { await TPDraw.files([new File([t], 'labelled.mol')]); }", TEN)
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 10", timeout=60000)
            assert count("a.isotope === 13") == 10
        step("a dropped molfile with two M  ISO lines keeps all ten labels", dropped)
        def pasted():
            clear()
            pg.evaluate("""t => { const d = document.querySelector('#kframe').contentDocument, dt = new DataTransfer(); dt.setData('text/plain', t);
                d.body.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true })); }""", TEN)
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 10", timeout=60000)
            assert count("a.isotope === 13") == 10
        step("a pasted molfile with two M  ISO lines keeps all ten labels", pasted)
        NAMED = "CC(=O)Oc1ccccc1C(=O)O aspirin\n[Na+].[Cl-] salt\nCCO\tethanol\n"     # a .smi file: a name after each SMILES
        def named_dropped():
            clear(); pg.evaluate("async t => { await TPDraw.files([new File([t], 'three.smi')]); }", NAMED)
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 18", timeout=60000)
        step("a dropped .smi with a name after each SMILES draws all three structures", named_dropped)
        def ring_cis_trans():
            clear(); pg.fill("#ex-smi", "C1CCC/C=C/CCC1"); pg.press("#ex-smi", "Enter")        # (E)-cyclononene
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 9", timeout=60000)
            raw = pg.evaluate(f"async () => await {KJ}.getSmiles()")
            assert "|t:" in raw, raw                                                           # Indigo writes the ring trans bond only in the CXSMILES block
            ring = lambda t: pg.evaluate("async t => (await import('/static/disegno-parziali.js')).ringSmiles(t)", t)
            assert ring(raw) == raw.strip(), ring(raw)
            assert ring("C1CC=CCC1 |SgD:1:MZLAB:+O::::|") == "C1CC=CCC1" and ring("CCO") == "CCO"   # another block is cut as before
        step("the SMILES for copying keeps the E of a double bond in a ring of nine", ring_cis_trans)
        def unknown_nuclide():
            clear(); pg.fill("#ex-smi", "[135I]"); pg.press("#ex-smi", "Enter")
            wait_for_js(pg, "document.getElementById('toast-container') && /135I/.test(document.getElementById('toast-container').textContent)", timeout=60000)
        step("a nuclide that is not in the table says so: «135I» has no formula", unknown_nuclide)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
