"""Draw, text and files that reach the editor: a paste inside one of Ketcher's own fields (text tool, Open dialog) is left alone, a compound name dropped on
the canvas draws nothing (as a pasted one), an empty file gets a notice, a UTF-16 molfile is read, one «Draw» runs at a time.
Needs the built site (tools/build_site.py) with the molkit .wasm (`open/1` reads the dropped files). Run from the repo root: python3 tests_e2e/e2e_draw_input.py"""
# covers: mzlab/web/draw.js, mzlab/web/disegno-cerca.js, mzlab/web/disegno-file.js
import sys, os, base64; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
DROP_FILE = """([b64, name]) => { const d = document.querySelector('#kframe').contentDocument, w = d.defaultView;
  const dt = new w.DataTransfer(); dt.items.add(new w.File([Uint8Array.from(atob(b64), c => c.charCodeAt(0))], name));
  d.body.dispatchEvent(new w.DragEvent('drop', {bubbles: true, cancelable: true, dataTransfer: dt})) }"""
DROP_TEXT = """(text) => { const d = document.querySelector('#kframe').contentDocument, w = d.defaultView;
  const dt = new w.DataTransfer(); dt.setData('text/plain', text);
  d.body.dispatchEvent(new w.DragEvent('drop', {bubbles: true, cancelable: true, dataTransfer: dt})) }"""
# a paste event with `text` on the element found by `sel` in the editor document: [reached the element, default prevented]
PASTE = """([sel, text]) => { const d = document.querySelector('#kframe').contentDocument, w = d.defaultView, el = d.querySelector(sel);
  if (!el) return null;
  const dt = new w.DataTransfer(); dt.setData('text/plain', text);
  const ev = new w.ClipboardEvent('paste', {bubbles: true, cancelable: true}); Object.defineProperty(ev, 'clipboardData', {value: dt});      // Firefox ignores it in the constructor
  let reached = false; el.addEventListener('paste', e => { reached = true; window.__repaste = e.clipboardData.getData('text/plain'); e.preventDefault(); e.stopPropagation(); }, {once: true});
  el.dispatchEvent(ev); return [reached, ev.defaultPrevented && !reached]; }"""
step = steps = Steps()
r = Run(port=8941, wd="/tmp/wd_draw_input")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1300, "height": 800})
        pg.click("#nav [data-v=draw]")
        wait_for_js(pg, "!!(window.TPDraw && TPDraw.ready()) && !document.getElementById('kframe').classList.contains('kwait')", timeout=90000)
        fr = pg.frame_locator("#kframe"); box = pg.locator("#kframe").bounding_box()
        smi = lambda: pg.evaluate(f"{KJ}.getSmiles()")
        note = lambda: pg.evaluate("(() => { const w = document.getElementById('smi-warn'); return w.hidden ? '' : w.textContent; })()")
        def clear():
            pg.evaluate(f"{KJ}.setMolecule('')"); pg.evaluate("(() => { const w = document.getElementById('smi-warn'); w.hidden = true; w.textContent = ''; })()")
            wait_for_js(pg, f"{KJ}.editor.struct().isBlank()", timeout=15000)
        b64 = lambda raw: base64.b64encode(raw).decode()

        def keyboard_paste():
            if BROWSER == "chromium": pg.context.grant_permissions(["clipboard-read", "clipboard-write"])
            for text, want in (("CCO ethanol", "CCO"), ("aspirin", "")):
                clear(); pg.evaluate("t => navigator.clipboard.writeText(t)", text)
                pg.mouse.click(box["x"] + 650, box["y"] + 650); pg.keyboard.press("Escape"); pg.keyboard.press("ControlOrMeta+v")
                if not want: wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=30000)
                for _ in range(60):       # the pasted drawing follows the pointer until a click: try until it is on the canvas; a refused name has its note already, one try
                    pg.mouse.move(box["x"] + 500, box["y"] + 300); pg.mouse.move(box["x"] + 520, box["y"] + 320); pg.mouse.down(); pg.mouse.up(); frames(pg, 10)
                    if smi() or not want: break
                assert smi() == want, (text, smi(), note())
            clear()
        step("Ctrl+V on the canvas draws a structure with its title and refuses a name", keyboard_paste)

        def text_tool():
            fr.locator('[data-testid="text"]:visible').first.click()
            pg.mouse.click(box["x"] + 500, box["y"] + 300)
            fr.locator("dialog [contenteditable=true]").first.wait_for(timeout=15000)
            got = pg.evaluate(PASTE, ["dialog [contenteditable=true]", "hello world"])
            fr.locator('dialog input[value="Cancel"]').click()
            assert got == [True, False], got
            assert note() == "", note()
        step("a paste of plain words inside the text tool reaches Ketcher's editor", text_tool)

        def open_dialog():
            fr.locator('[data-testid="open-file-button"]:visible').first.click()
            fr.locator('[data-testid="paste-from-clipboard-button"]').click()
            fr.locator("textarea:not(.cliparea)").wait_for(timeout=15000)
            got = pg.evaluate(PASTE, ["textarea:not(.cliparea)", "my notes"])
            assert got == [True, False], got
            assert note() == "", note()
            pg.keyboard.press("Escape")
        step("a paste inside the Open dialog's text box reaches it", open_dialog)

        def canvas_name():
            clear()
            got = pg.evaluate(PASTE, [".cliparea", "aspirin"])
            assert got == [False, True], got
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=30000)       # the reader answers, then the note
            assert "not found" in note(), note()
        step("a name pasted on the canvas is still stopped with the note", canvas_name)

        def canvas_structure():
            clear()
            got = pg.evaluate(PASTE, [".cliparea", "CCO ethanol"])
            assert got == [False, True], "held until the reader answers: " + str(got)
            wait_for_js(pg, "window.__repaste === 'CCO ethanol'", timeout=30000)
            assert note() == "", note()
        step("a SMILES with its title is held, read, and handed to Ketcher as typed", canvas_structure)

        def one_line_xml():
            clear()
            got = pg.evaluate(PASTE, [".cliparea", '<?xml version="1.0"?><CDXML><page><fragment/></page></CDXML>'])
            assert got == [True, False], got
        step("a one-line CDXML pasted on the canvas is handed to Ketcher's reader", one_line_xml)

        def dropped_name():
            clear(); pg.evaluate(DROP_TEXT, "aspirin")
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=15000)
            assert "not found" in note(), note()
            assert smi() == "", smi()
        step("a compound name dropped on the canvas draws nothing and shows the note", dropped_name)

        def dropped_name_file():
            clear(); pg.evaluate(DROP_FILE, [b64(b"aspirin\n"), "name.txt"])
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=15000)
            assert "name.txt" in note() and "Could not read" in note(), note()
            assert smi() == "", smi()
        step("a dropped file holding only a name draws nothing and is named in the notice", dropped_name_file)

        def dropped_smiles():
            clear(); pg.evaluate(DROP_TEXT, "CCO")
            wait_for_js(pg, f"!{KJ}.editor.struct().isBlank()", timeout=15000)
            assert smi() == "CCO", smi()
        step("a SMILES dropped on the canvas is still drawn", dropped_smiles)

        def dropped_lines():
            for how, text, atoms in (("text", "CC=O.OCC>>CC(=O)OCC", 12), ("file", "CC=O.OCC>>CC(=O)OCC\n", 12), ("text", "CCO ethanol", 3), ("file", "CCO ethanol\n", 3), ("text", "C[C@H](N)C(=O)O |a:1|", 6), ("file", "C[C@H](N)C(=O)O |a:1|\n", 6)):
                clear()
                if how == "text": pg.evaluate(DROP_TEXT, text)
                else: pg.evaluate(DROP_FILE, [b64(text.encode()), "line.smi"])
                wait_for_js(pg, f"!{KJ}.editor.struct().isBlank() || !document.getElementById('smi-warn').hidden", timeout=15000)
                assert note() == "", (how, text, note())
                assert pg.evaluate(f"{KJ}.editor.struct().atoms.size") == atoms, (how, text, pg.evaluate(f"{KJ}.editor.struct().atoms.size"))
        step("a dropped one-line reaction SMILES, titled .smi line or CXSMILES is drawn, as text and as a file", dropped_lines)

        def empty_file():
            for raw in (b"", b" \r\n\t\n"):
                clear(); pg.evaluate(DROP_FILE, [b64(raw), "empty.mol"])
                wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=15000)
                assert "empty.mol" in note() and "Could not read" in note(), note()
        step("an empty dropped file gets a notice with its name", empty_file)

        def utf16():
            clear(); pg.evaluate(f"{KJ}.setMolecule('CCO')"); wait_for_js(pg, f"!{KJ}.editor.struct().isBlank()", timeout=15000)
            mol = pg.evaluate(f"{KJ}.getMolfile()")
            for name, raw in (("le.mol", b"\xff\xfe" + mol.encode("utf-16-le")), ("be.mol", b"\xfe\xff" + mol.encode("utf-16-be")), ("bom8.mol", b"\xef\xbb\xbf" + mol.encode())):
                clear(); pg.evaluate(DROP_FILE, [b64(raw), name])
                wait_for_js(pg, f"!{KJ}.editor.struct().isBlank() || !document.getElementById('smi-warn').hidden", timeout=15000)
                assert smi() == "CCO", (name, smi(), note())
        step("a molfile saved as UTF-16 (either byte order) or UTF-8 with a byte order mark is read", utf16)

        def overlap():
            """Ketcher answers only one of two overlapping calls: a molfile asked while the drawing changes used to wait forever."""
            for smiles in ("CCN", "CCCO", "CCCN", "CCO"):
                clear(); pg.evaluate(f"""s => {{ window.__mol = ''; {KJ}.setMolecule(s).then(() => {KJ}.getMolfile()).then(m => {{ window.__mol = m; }}); }}""", smiles)
                wait_for_js(pg, "window.__mol.includes('M  END')", timeout=15000)
        step("a molfile asked for right after a change of the drawing is answered", overlap)

        SAVED_O = """/"label":\\s*"O"/.test(NB.ket || '')"""                 # the autosave runs once the changes have stopped
        def double_draw():
            clear(); wait_for_js(pg, "!" + SAVED_O, timeout=15000)
            pg.evaluate(f"(() => {{ const k = {KJ}, add = k.addFragment.bind(k); window.__adds = 0; window.__add0 = k.addFragment; k.addFragment = x => {{ window.__adds++; return add(x); }}; }})()")
            pg.fill("#ex-smi", "CCO")
            pg.evaluate("(() => { const b = document.getElementById('ex-load'); b.click(); b.click(); })()")
            wait_for_js(pg, SAVED_O, timeout=15000)                         # saved after the last change: a second drawing would be in by now
            assert pg.evaluate("window.__adds") == 1, pg.evaluate("window.__adds")
            assert smi() == "CCO" and pg.input_value("#ex-smi") == "", (smi(), pg.input_value("#ex-smi"))
            pg.evaluate(f"void ({KJ}.addFragment = window.__add0)")
        step("a double click on «Draw» draws the structure once", double_draw)

        def pick_while_drawing():
            clear()                 # the first addFragment (CCO, as typed or as the engine's laid-out molfile since #4477) types CCN and clicks «Draw» again
            pg.evaluate(f"""(() => {{ const k = {KJ}, add = k.addFragment.bind(k); k.addFragment = async x => {{ k.addFragment = add; const f = document.getElementById('ex-smi'); f.value = 'CCN'; document.getElementById('ex-load').click(); return add(x); }}; }})()""")
            pg.fill("#ex-smi", "CCO"); pg.click("#ex-load")
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 6 && document.getElementById('ex-smi').value === ''", timeout=15000)
        step("a text entered while a draw runs is drawn next, not lost", pick_while_drawing)

        def side_by_side():
            clear()                 # five structures as typed or laid out by the engine, one as InChI (Ketcher's own layout): the third one used to cover the second
            for n, smiles in enumerate(["c1ccccc1O", "CCCCCCO", "CC(=O)Nc1ccc(O)cc1", "InChI=1S/C2H6O/c1-2-3/h3H,2H2,1H3", "CCN"], 1):
                pg.fill("#ex-smi", smiles); pg.click("#ex-load")
                wait_for_js(pg, f"document.getElementById('ex-smi').value === '' && {KJ}.editor.struct().frags.size === {n}", timeout=15000)
            boxes = pg.evaluate(f"""(() => {{ const by = new Map(); {KJ}.editor.struct().atoms.forEach(a => {{ const b = by.get(a.fragment) || [1e9, -1e9]; by.set(a.fragment, [Math.min(b[0], a.pp.x), Math.max(b[1], a.pp.x)]); }}); return [...by.values()].sort((a, b) => a[0] - b[0]); }})()""")
            assert len(boxes) == 5 and all(b[0] - a[1] > 1 for a, b in zip(boxes, boxes[1:])), boxes
        step("structures added one after the other stand side by side", side_by_side)

        def one_undo():
            clear(); size = f"{KJ}.editor.struct().atoms.size"
            for smiles, atoms in (("CC(=O)Nc1ccc(O)cc1", 11), ("CCN", 14)):
                pg.fill("#ex-smi", smiles); pg.click("#ex-load"); wait_for_js(pg, f"{size} === {atoms} && document.getElementById('ex-smi').value === ''", timeout=15000)
            for left in (11, 0):
                pg.evaluate(f"{KJ}.editor.undo()"); assert pg.evaluate(size) == left, (left, pg.evaluate(size))
        step("one undo takes back one Quick draw, the first one too", one_undo)

        def several_files():
            clear()
            pg.evaluate("""list => { const d = document.querySelector('#kframe').contentDocument, w = d.defaultView, dt = new w.DataTransfer();
              for (const [name, text] of list) dt.items.add(new w.File([text], name));
              d.body.dispatchEvent(new w.DragEvent('drop', {bubbles: true, cancelable: true, dataTransfer: dt})) }""", [["a.smi", "CCO"], ["b.smi", "not a structure"], ["c.smi", "CCN"], ["d.smi", "CCCl"]])
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 9", timeout=30000)
            assert sorted(smi().split(".")) == ["CCCl", "CCN", "CCO"], smi()
            assert "b.smi" in note(), ("the unreadable file is still named after the others", note())
        step("every file dropped together on the canvas is added", several_files)

        def dropped_column():
            for kind in ("text", "file"):
                def drop(text):
                    if kind == "text": pg.evaluate(DROP_TEXT, text)
                    else: pg.evaluate(DROP_FILE, [b64(text.encode()), "column.smi"])
                clear()
                pg.evaluate(f"{KJ}.setMolecule('CO')")
                drop("CCN\r\nCCCO\r\n")
                wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 9 || !document.getElementById('smi-warn').hidden", 15000)
                assert not note() and sorted(smi().split(".")) == ["CCCO", "CCN", "CO"], (kind, smi(), note())
                before = pg.evaluate(f"{KJ}.getKet()")
                for bad in ("CCN\naspirin\n", "CCN\n" * 51):
                    pg.evaluate("document.getElementById('smi-warn').hidden = true")
                    drop(bad)
                    wait_for_js(pg, "!document.getElementById('smi-warn').hidden", 15000)
                    assert pg.evaluate(f"{KJ}.getKet()") == before, (kind, smi())
                    if kind == "file": assert "column.smi" in note(), note()
        step("dropped text and files add a SMILES column together or leave the drawing intact", dropped_column)

        def pasted_column():
            handed = """([text]) => new Promise(ok => { const d = document.querySelector('#kframe').contentDocument, w = d.defaultView, el = d.querySelector('.cliparea');
              const send = t => { const dt = new w.DataTransfer(), ev = new w.ClipboardEvent('paste', {bubbles: true, cancelable: true}); dt.setData('text/plain', t); Object.defineProperty(ev, 'clipboardData', {value: dt}); return ev; };
              el.addEventListener('paste', e => { e.preventDefault(); e.stopPropagation(); ok(e.clipboardData.getData('text/plain')); }, {once: true}); el.dispatchEvent(send(text)); })"""
            clear()
            assert pg.evaluate(handed, ["CCO\nCCN\r\n"]) == "CCO.CCN", "one structure a line"
            assert pg.evaluate(handed, ["  CCS"]) == "CCS", "a space in front"
            assert pg.evaluate(PASTE, [".cliparea", "aspirin\ncaffeine"]) == [False, True]
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=30000)
        step("a column of SMILES pasted on the canvas is one drawing, a column of names has the note", pasted_column)

        def silent_editor():
            clear()
            pg.evaluate(f"""(() => {{ const k = {KJ}; window.__add = k.addFragment; k.addFragment = () => new Promise(() => {{}});
              const st = window.setTimeout; window.__st = st; window.setTimeout = (f, ms, ...a) => st(f, ms === 20000 ? 300 : ms, ...a); }})()""")
            pg.fill("#ex-smi", "CCO"); pg.click("#ex-load")
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=15000)
            assert "did not answer" in note(), note()
            pg.evaluate(f"(() => {{ {KJ}.addFragment = window.__add; window.setTimeout = window.__st; }})()")
            pg.click("#ex-load")                                             # the button is not left dead
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 3", timeout=15000)
        step("an editor that never answers gets a notice and «Draw» works again", silent_editor)

        def late_editor():
            clear()
            pg.evaluate(f"""(() => {{ const k = {KJ}, get = k.getKet.bind(k), add = k.addFragment.bind(k); window.__adds = 0; window.__late = false;
              k.addFragment = x => {{ window.__adds++; return add(x); }};
              k.getKet = () => new Promise(ok => {{ window.__answer = () => {{ k.getKet = get; get().then(ok).then(() => {{ window.__late = true; }}); }}; }});
              const st = window.setTimeout; window.__st = st; window.setTimeout = (f, ms, ...a) => st(f, ms === 20000 ? 300 : ms, ...a); }})()""")
            pg.fill("#ex-smi", "CCO"); pg.click("#ex-load")
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=15000)
            assert "did not answer" in note(), note()
            pg.evaluate("(() => { window.setTimeout = window.__st; window.__answer(); })()")          # the editor answers after the limit
            wait_for_js(pg, "window.__late", timeout=15000)
            pg.evaluate("new Promise(ok => requestAnimationFrame(() => requestAnimationFrame(ok)))")
            assert pg.evaluate("window.__adds") == 0 and smi() == "", (pg.evaluate("window.__adds"), smi())
            pg.click("#ex-load")
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 3 && document.getElementById('ex-smi').value === ''", timeout=15000)
            assert pg.evaluate("window.__adds") == 1, pg.evaluate("window.__adds")
        step("an editor that answers after the limit adds nothing late, and the next «Draw» draws once", late_editor)

        def element_words():
            clear(); pg.evaluate(DROP_TEXT, "Co nitrate")
            wait_for_js(pg, "!document.getElementById('smi-warn').hidden", timeout=15000)
            assert "not found" in note() and smi() == "", (note(), smi())
        step("a name whose first word is spelled like atoms draws nothing", element_words)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
if any(v != "ok" for _, v in steps): sys.exit(1)
