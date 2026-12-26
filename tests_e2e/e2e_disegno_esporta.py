"""Disegno with the trimmed Ketcher bundle (no macromolecules mode, empty monomer library): a structure is drawn from SMILES, a bond is added with the editor,
and the result exports as SMILES, molfile V2000 and .ket, and through the MOL / SDF buttons (Rust writer, sdf/1) as one .mol and one SDF record
per structure with its data items; the macromolecules switch is not in the page."""
# covers: mzlab/web/disegno-nomi.js, mzlab/web/disegno-esporta.js, mzlab/web/disegno-etichette.js
import json, sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
def poll(cond, n=40):
    for _ in range(n):
        if cond(): return
        frames(pg, 15)
    raise AssertionError("state not reached")
r = Run(port=8865, wd="/tmp/wd_desporta")
try:
    with sync_playwright() as p:
        global pg
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=90000)
        K = "document.querySelector('#kframe').contentWindow.ketcher"
        def small_labels():
            pg.evaluate("() => { for (const id of ['lb-f','lb-m']) document.getElementById(id).checked = true; }")
            gaps = []
            for smi, formula in [("CC(=O)Nc1ccc(O)cc1", "C8H9NO2"), ("C[NH3+]", "CH6N+"), ("[2H]O[2H]", "D2O")]:
                assert pg.evaluate("s => TPDraw.load(s)", smi)
                poll(lambda: pg.evaluate("document.querySelector('#kframe').contentDocument.querySelector('#mzlab-labels text')?.textContent") == formula)
                box, lines = pg.evaluate("""async () => {
                    const k = document.querySelector('#kframe').contentWindow.ketcher;
                    const svg = async blob => new DOMParser().parseFromString(await blob.text(), 'image/svg+xml');
                    const raw = await svg(await k.generateImage(await k.getKet(), {outputFormat:'svg', backgroundColor:'255,255,255'}));
                    const out = await svg(await TPDraw.image('svg'));
                    return [raw.documentElement.getAttribute('viewBox').split(' ').map(Number),
                            [...out.querySelectorAll('text')].map(t => [+t.getAttribute('x'), +t.getAttribute('y'), t.getAttribute('text-anchor')])];
                }""")
                assert len(lines) == 2, (smi, lines)
                if gaps:
                    assert all(anchor == "middle" and abs(x - box[0] - box[2]/2) < 0.5 and y > box[1] + box[3]
                               for x, y, anchor in lines), (smi, box, lines)
                gaps.append(lines[1][1] - lines[0][1])
            assert min(gaps) > 16 and max(gaps) - min(gaps) < 0.01, gaps
        step("small ions and deuterated molecules use centred SVG labels with normal line spacing", small_labels)
        pg.evaluate("TPDraw.load('CC(=O)Nc1ccc(O)cc1')"); poll(lambda: len(pg.evaluate("TPDraw.smiles()")) > 5)       # paracetamol: 11 heavy atoms
        def smiles():
            smi = pg.evaluate("TPDraw.smiles()")
            assert smi.count("c") == 6 and smi.count("N") == 1 and smi.count("O") == 2, smi
        step("SMILES export of a loaded structure", smiles)
        def molfile():
            mol = pg.evaluate(f"{K}.getMolfile()")
            assert "V2000" in mol, mol[:120]
            n = int(mol.split("\n")[3][:3]); assert n == 11, ("heavy atoms", n)
        step("molfile export", molfile)
        def draw_more():
            pg.evaluate(f"{K}.addFragment('CCO')"); poll(lambda: "." in pg.evaluate("TPDraw.smiles()"))
            smi = pg.evaluate("TPDraw.smiles()")
            assert len(smi.split(".")) == 2, smi
            ket = pg.evaluate(f"{K}.getKet()")
            assert '"mol1"' in ket and "monomer" not in ket.lower(), ket[:200]
        step("a second structure is added and the .ket has no monomers", draw_more)
        def mol_sdf():
            pg.click("#ex-open"); assert pg.input_value("#ex-fmt") == "ket" and not pg.is_visible("#ex-ion"), "default .ket; the ion select shows only for SDF"
            pg.select_option("#ex-fmt", "sdf"); assert pg.is_visible("#ex-ion") and pg.evaluate("document.querySelector('#ex-ion').closest('label').innerText").startswith("Adduct for the SDF m/z")
            pg.select_option("#ex-fmt", "mol"); assert not pg.is_visible("#ex-ion") and not pg.is_visible("#ex-nobg")
            pg.select_option("#ex-fmt", "sdf"); pg.select_option("#ex-ion", "[M+H]+")
            pg.keyboard.press("Escape"); assert not pg.is_visible("#ex-dlg") and pg.evaluate("document.activeElement.id") == "ex-open"
            with pg.expect_download(timeout=60000) as d: export_click(pg, "sdf")      # the last chosen ion
            sdf = open(d.value.path(), encoding="utf-8").read()
            stem = d.value.suggested_filename[:-4]
            # the layout change does not touch the files: the bytes of the buttons are those of the engine request
            direct = pg.evaluate("async([k, ion, name]) => (await import('/static/disegno-esporta.js')).exportText(document.querySelector('#kframe').contentWindow.ketcher, k, ion, name)", ["sdf", "[M+H]+", stem])
            assert direct == sdf, "SDF button bytes differ from the engine request"
            # the notebook is written in the background (debounced), possibly after the download: wait for it, then assert
            try: pg.wait_for_function("fetch('api/notebook').then(r => r.json()).then(n => n.drawIon === '[M+H]+')", timeout=20000)
            except Exception: pass
            assert pg.evaluate("fetch('api/notebook').then(r => r.json()).then(n => n.drawIon)") == "[M+H]+", "the ion is saved with the panel settings"
            assert d.value.suggested_filename.endswith(".sdf"), d.value.suggested_filename
            recs = [x for x in sdf.split("$$$$\n") if x.strip()]
            assert len(recs) == 2, sdf[:400]
            forms = sorted(x.split("> <MZLAB_FORMULA>\n")[1].split("\n")[0] for x in recs)
            assert forms == ["C2H6O", "C8H9NO2"], forms
            assert all("> <MZLAB_ION>\n[M+H]+\n" in x and "> <MZLAB_HASH>\nmol2:" in x for x in recs), sdf[:600]
            assert "152.0706" in sdf, "paracetamol [M+H]+"
            with pg.expect_download(timeout=60000) as d: export_click(pg, "mol")
            mol = open(d.value.path(), encoding="utf-8").read()
            assert pg.evaluate("async([k, ion, name]) => (await import('/static/disegno-esporta.js')).exportText(document.querySelector('#kframe').contentWindow.ketcher, k, ion, name)", ["mol", "[M+H]+", d.value.suggested_filename[:-4]]) == mol, "MOL button bytes differ"
            assert d.value.suggested_filename.endswith(".mol") and mol.endswith("M  END\n") and "$$$$" not in mol and "> <" not in mol, mol[-200:]
            assert int(mol.split("\n")[3][:3]) == 14, mol.split("\n")[3]
            assert pg.evaluate("document.querySelector('#ex-warn').hidden"), pg.inner_text("#ex-warn")
        step("MOL and SDF are written by the engine: one record per structure with formula, ion, m/z and hash", mol_sdf)
        def numbered_names():
            for stem, expected in [("sample", "sample"), ("sample-2", "sample-2"), ("sample", "sample-3"),
                                   ("sample-3", "sample-3-2"), ("sample", "sample-4")]:
                with pg.expect_download() as download:
                    export_click(pg, "ket", name=stem)
                assert download.value.suggested_filename == expected + ".ket", download.value.suggested_filename
            with pg.expect_download() as download:
                export_click(pg, "mol", name="sample")
            assert download.value.suggested_filename == "sample.mol"
        step("typed and automatic suffixes stay distinct within each export format", numbered_names)
        def dative():
            ket = json.loads(pg.evaluate(f"{K}.getKet()")); mol = {**ket["mol0"], "atoms": [{"label": "N", "location": [5, -5, 0]}, {"label": "B", "location": [6, -5, 0]}], "bonds": [{"type": 9, "atoms": [0, 1]}]}
            pg.evaluate(f"k => {K}.setMolecule(k).then(() => 1)", json.dumps({"root": {"nodes": [{"$ref": "mol0"}]}, "mol0": mol}))
            poll(lambda: pg.evaluate(f"[...{K}.editor.struct().bonds.values()].map(b => b.type).join()") == "9")
            with pg.expect_download(timeout=60000) as d: export_click(pg, "mol")
            text = open(d.value.path(), encoding="utf-8").read(); assert "M  V30 1 9 1 2" in text, text
            export_click(pg, "sdf"); poll(lambda: not pg.evaluate("document.querySelector('#ex-warn').hidden"))
            said = pg.inner_text("#ex-warn"); assert "bond type 9" in said and "Reload" not in said, said
        step("a dative bond stays dative in the .mol, and the .sdf names it instead of writing a single bond", dative)
        def no_macro():
            assert not pg.evaluate("!!document.querySelector('#kframe').contentDocument.querySelector('[data-testid=polymer-toggler]')")
        step("the macromolecules switch is not in the editor", no_macro)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
