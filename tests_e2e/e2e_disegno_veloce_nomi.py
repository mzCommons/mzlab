"""Disegno, Quick draw with a compound name: Enter on a name draws its first suggestion, a name that is not found draws nothing and shows a note (never junk query atoms),
a pasted name on the canvas shows the same note; SMILES and InChI keep drawing. Needs the built site (tools/build_site.py).
Run from the repo root: python3 tests_e2e/e2e_disegno_veloce_nomi.py"""
# covers: mzlab/web/disegno-cerca.js, mzlab/web/molecules-field.js
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()

r = Run(port=8938, wd="/tmp/wd_dveloce")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1300, "height": 900})
        errors = []
        pg.on("pageerror", lambda e: errors.append(str(e)))
        pg.evaluate("() => { location.hash = '#/draw'; }")
        wait_for_js(pg, "!!(window.TPDraw && TPDraw.ready()) && document.getElementById('kframe').classList.contains('kwait') === false", timeout=90000)
        wait_for_js(pg, "document.getElementById('ex-smi').getAttribute('role') === 'combobox'", timeout=30000)
        smiles = lambda: pg.evaluate("async () => String(await TPDraw.smiles())")
        note = lambda: pg.evaluate("() => { const w = document.getElementById('smi-warn'); return w.hidden ? '' : w.textContent; }")
        def clear():
            pg.evaluate("() => document.getElementById('kframe').contentWindow.ketcher.editor.clear()")
        def type_into(text):
            pg.fill("#ex-smi", ""); pg.focus("#ex-smi"); pg.keyboard.type(text, delay=20)

        def name_enter():
            clear(); type_into("caffeine"); pg.keyboard.press("Enter")
            wait_for_js(pg, "document.getElementById('ex-smi').value === ''", timeout=60000)
            s = smiles()
            assert "n" in s.lower() and "." not in s and len(s) > 10, s
        step("a name plus Enter draws the first suggestion", name_enter)

        def short_name():
            clear(); type_into("DEGDMA"); pg.keyboard.press("Enter")
            wait_for_js(pg, "document.getElementById('ex-smi').value === ''", timeout=60000)
            s = smiles()
            assert (s.count("C"), s.count("O"), s.count("=")) == (12, 5, 4), s      # C12H18O5: two methacrylates
        step("a short name (DEGDMA) draws its compound", short_name)

        def shared_name():
            clear(); type_into("CBZ"); pg.click("#ex-load")
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden && document.querySelectorAll('.molc [role=option]').length > 1", timeout=30000)
            rows = pg.evaluate("() => [...document.querySelectorAll('.molc [role=option] .molc-n')].map(o => o.textContent)")
            assert set(rows[:2]) == {"carbamazepine", "carbendazim"}, rows
            assert smiles() == "" and pg.input_value("#ex-smi") == "CBZ", smiles()
            pg.click(".molc [role=option]:has-text('carbendazim')")
            wait_for_js(pg, "document.getElementById('ex-smi').value === ''", timeout=30000)
            assert "." not in smiles() and "OC" in smiles(), smiles()
        step("a short name of two compounds (CBZ) shows both and draws the one picked", shared_name)

        def name_button():
            clear(); type_into("aspirina"); pg.click("#ex-load")
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=30000)
            assert "SMILES" in note() and "invalid" not in note().lower() and "non valido" not in note().lower(), note()
            s = smiles()
            assert s == "" and "*" not in s, s
            assert pg.input_value("#ex-smi") == "aspirina"
        step("an unknown name draws nothing and shows the note", name_button)

        def plain():
            clear(); pg.fill("#ex-smi", "CCO"); pg.focus("#ex-smi"); pg.keyboard.press("Enter")
            wait_for_js(pg, "document.getElementById('ex-smi').value === ''", timeout=30000)
            assert smiles() == "CCO", smiles()
            clear(); pg.fill("#ex-smi", "InChI=1S/CH4/h1H4"); pg.click("#ex-load")
            wait_for_js(pg, "document.getElementById('ex-smi').value === ''", timeout=30000)
            assert smiles() == "C", smiles()
        step("SMILES and InChI still draw", plain)

        def paste():
            clear()
            pg.evaluate("""() => { const d = document.getElementById('kframe').contentDocument, dt = new DataTransfer(); dt.setData('text/plain', 'aspirina');
              const e = new ClipboardEvent('paste', { bubbles: true, cancelable: true }); Object.defineProperty(e, 'clipboardData', { value: dt });      // Firefox ignores it in the constructor
              (d.activeElement || d.body).dispatchEvent(e); }""")
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=15000)
            assert smiles() == "", smiles()
        step("a name pasted on the canvas shows the note", paste)
        step("no page error", lambda: (_ for _ in ()).throw(AssertionError(errors[:2])) if errors else None)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s[1][:4].ljust(5), s[0], "" if s[1] == "ok" else s[1])
print("FAIL" if bad else "OK")
sys.exit(1 if bad else 0)
