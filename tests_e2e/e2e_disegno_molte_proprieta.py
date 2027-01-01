"""Disegno, a molecule with more than 8 labelled or charged atoms keeps all of them. V2000 writes 8 entries to an `M  ISO`/`M  CHG` line and goes on on a second line;
Ketcher reads only the first line of a tag, so 13C16 palmitic acid drew as 13C8 (a wrong mass without a message). `open/1` joins the lines before the editor reads them:
the three routes that go through the engine (Quick draw, a dropped file, pasted text) are tried with invented labelled and charged structures.
Needs the built site (tools/build_site.py). Run from the repo root: python3 tests_e2e/e2e_disegno_molte_proprieta.py"""
# covers: mzlab/web/disegno-file.js, mzlab/web/disegno-cerca.js
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()
PALMITIC = "[13CH3]" + "[13CH2]" * 14 + "[13C](=O)O"                                  # all sixteen carbons labelled
SALT = "O=C([O-])CN(CCN(CC(=O)[O-])CC(=O)[O-])CCN(CC(=O)[O-])CC(=O)[O-].[Ca+2].[Na+].[Na+].[Na+]"   # nine charged atoms
MOLFILE = "\n  t\n\n 10  9  0  0  0  0  0  0  0  0999 V2000\n" + "".join(f"{i:10.4f}{0:10.4f}{0:10.4f} C   0  0  0  0  0  0  0  0  0  0  0  0\n" for i in range(10)) \
    + "".join(f"{i:3d}{i + 1:3d}  1  0\n" for i in range(1, 10)) + "M  ISO  8" + "".join(f" {i:3d}  13" for i in range(1, 9)) + "\nM  ISO  2   9  13  10  13\nM  END\n"
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
r = Run(port=8944, wd="/tmp/wd_molte_proprieta")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.evaluate("() => { location.hash = '#/draw'; }")
        wait_for_js(pg, "!!(window.TPDraw && TPDraw.ready()) && document.getElementById('kframe').classList.contains('kwait') === false", timeout=90000)
        def clear(): pg.evaluate(f"async () => {{ await {KJ}.setMolecule(''); }}"); pg.wait_for_timeout(300)
        atoms = lambda pred: pg.evaluate(f"() => [...{KJ}.editor.struct().atoms.values()].filter(a => {pred}).length")

        def quick_isotopes():
            clear(); pg.fill("#ex-smi", PALMITIC); pg.press("#ex-smi", "Enter")
            wait_for_js(pg, "document.getElementById('ds-formula').textContent === '13C16H32O2'", timeout=60000)
            assert pg.inner_text("#ds-mass").startswith("272.29"), pg.inner_text("#ds-mass")
            assert atoms("a.isotope === 13") == 16
        step("Quick draw of 13C16 palmitic acid: 13C16H32O2, 272.29 Da", quick_isotopes)

        def quick_charges():
            clear(); pg.fill("#ex-smi", SALT); pg.press("#ex-smi", "Enter")
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 31", timeout=60000)
            assert atoms("!!a.charge") == 9 and atoms("a.charge === 2") == 1 and atoms("a.charge === 1") == 3
        step("Quick draw of a salt with nine charged atoms keeps all nine", quick_charges)

        def dropped():
            clear(); pg.evaluate("async t => { await TPDraw.files([new File([t], 'labelled.mol')]); }", MOLFILE)
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 10", timeout=60000)
            assert atoms("a.isotope === 13") == 10
        step("a dropped molfile with two M  ISO lines keeps all ten labels", dropped)

        def pasted():
            clear()
            pg.evaluate("""t => { const d = document.querySelector('#kframe').contentDocument, dt = new DataTransfer(); dt.setData('text/plain', t);
                d.body.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true })); }""", MOLFILE)
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 10", timeout=60000)
            assert atoms("a.isotope === 13") == 10
        step("a pasted molfile with two M  ISO lines keeps all ten labels", pasted)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
