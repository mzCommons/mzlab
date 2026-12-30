"""The one combobox of the page (combobox.js): same keys in every field, the chip, the calm error note and the history of a field kind.
Builds a plain field on the page with invented rows and checks the roles, the names a screen reader hears, ↑ ↓ (round), Enter, Tab, Esc (the list first,
then the field), the chip and the note under the field, and the last 10 texts of a kind that survive a reload. Needs the built site. Synthetic rows only."""
# covers: mzlab/web/combobox.js, mzlab/web/explore.js
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

step = steps = Steps()

HOST = """async () => {
  await loadScript('combobox.js');
  const h = document.createElement('div'); h.id = 'cb-host'; h.style.cssText = 'position:fixed;left:16px;top:60px;width:360px;z-index:5000;background:var(--panel);padding:8px';
  h.innerHTML = '<input id="cb-in" type="text" aria-label="Test field"><div id="cb-after">after</div>'; document.body.appendChild(h);
  const names = ['Alpha', 'Alphabet', 'Alpine', 'Beta'];
  window.__picked = []; window.__outcome = 'none';
  window.__cb = COMBO.attach(document.getElementById('cb-in'), { id: 'cb-list', label: 'Test names', kind: 'e2e-test', min: 2,
    rows: q => names.filter(n => n.toLowerCase().startsWith(q.toLowerCase())).map(n => ({ name: n, formula: 'F' + n.length })),
    text: r => r.name, count: n => n + ' names', none: 'No name' });
}"""

r = Run(port=8981, wd="/tmp/wd_combobox")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1280, "height": 800})
        pg.wait_for_selector("#drop", timeout=120000)
        pg.evaluate(HOST)
        i = "#cb-in"
        opts = lambda: pg.eval_on_selector_all("#cb-list [role=option]", "e => e.map(x => x.firstChild.textContent)")
        sel = lambda: pg.eval_on_selector_all("#cb-list [aria-selected=true]", "e => e.map(x => x.firstChild.textContent)")
        def roles():
            assert pg.get_attribute(i, "role") == "combobox" and pg.get_attribute(i, "aria-autocomplete") == "list"
            assert pg.get_attribute(i, "aria-controls") == "cb-list" and pg.get_attribute(i, "aria-expanded") == "false"
            assert pg.get_attribute("#cb-list", "role") == "listbox" and pg.get_attribute("#cb-list", "aria-label") == "Test names"
            pg.fill(i, "al"); pg.wait_for_selector("#cb-list [role=option]")
            assert opts() == ["Alpha", "Alphabet", "Alpine"], opts()
            assert pg.get_attribute(i, "aria-expanded") == "true"
            assert pg.inner_text("#cb-host [role=status]") == "3 names", pg.inner_text("#cb-host [role=status]")
            assert pg.evaluate("[...document.querySelectorAll('#cb-list [role=option]')].every(e => e.getBoundingClientRect().height >= 24)")
        step("roles, names and the count a screen reader hears; rows at least 24 px high", roles)
        def arrows():
            pg.focus(i); pg.fill(i, "al"); pg.wait_for_selector("#cb-list [role=option]")
            assert sel() == [], sel()
            pg.press(i, "ArrowDown"); assert sel() == ["Alpha"], sel()
            pg.press(i, "ArrowDown"); pg.press(i, "ArrowDown"); assert sel() == ["Alpine"], sel()
            pg.press(i, "ArrowDown"); assert sel() == ["Alpha"], "wraps round: " + str(sel())
            pg.press(i, "ArrowUp"); assert sel() == ["Alpine"], sel()
            assert pg.get_attribute(i, "aria-activedescendant") == pg.eval_on_selector("#cb-list [aria-selected=true]", "e => e.id")
        step("↑ ↓ move through the rows and wrap round", arrows)
        def enter():
            pg.press(i, "ArrowDown"); pg.press(i, "Enter")
            assert pg.input_value(i) == "Alpha" and opts() == [] and pg.get_attribute(i, "aria-expanded") == "false", pg.input_value(i)
        step("Enter uses the marked row and closes the list", enter)
        def tab():
            pg.fill(i, "alph"); pg.wait_for_selector("#cb-list [role=option]"); pg.press(i, "ArrowDown"); pg.press(i, "ArrowDown")
            pg.press(i, "Tab"); assert pg.input_value(i) == "Alphabet", pg.input_value(i)
            assert pg.evaluate("document.activeElement.id") == "cb-in", "Tab accepts and the focus stays"
        step("Tab accepts the marked row", tab)
        def esc():
            pg.fill(i, "al"); pg.wait_for_selector("#cb-list [role=option]"); pg.press(i, "Escape")
            assert opts() == [] and pg.input_value(i) == "al", "the first Esc closes the list only"
            pg.press(i, "Escape"); assert pg.input_value(i) == "", "the second Esc clears the field"
        step("Esc closes the list, a second Esc clears the field", esc)
        def mouse():
            pg.fill(i, "al"); pg.wait_for_selector("#cb-list [role=option]")
            pg.click("#cb-list [role=option] >> nth=2"); assert pg.input_value(i) == "Alpine" and pg.evaluate("document.activeElement.id") == "cb-in"
        step("a click on a row picks it and the field keeps the focus", mouse)
        def chip_note():
            pg.evaluate("__cb.chip('formula')"); assert pg.inner_text("#cb-host .combo-chip") == "formula"
            pg.evaluate("(() => { document.getElementById('cb-in').value = 'C9H8O4 [M-X]-'; __cb.error('This adduct is not known', { from: 7, to: 13 }); })()")
            assert pg.get_attribute(i, "aria-invalid") == "true"
            note = pg.eval_on_selector("#cb-host .campo-msg", "e => ({ t: e.textContent, role: e.getAttribute('role'), id: e.id, bad: e.querySelector('mark') && e.querySelector('mark').textContent })")
            assert note["t"].startswith("This adduct is not known") and note["role"] == "status" and note["bad"] == "[M-X]-", note
            assert pg.get_attribute(i, "aria-describedby") == note["id"]
            pg.fill(i, "al"); assert pg.get_attribute(i, "aria-invalid") is None, "the note goes at the next key"
            pg.evaluate("__cb.chip('')"); assert pg.locator("#cb-host .combo-chip").is_hidden()
            assert pg.evaluate("document.querySelector('#cb-host .combo-line').hidden")
        step("the chip says what the text was read as; the note names the bad part and never blocks", chip_note)
        def history():
            pg.evaluate("localStorage.removeItem('mzlab.combo.e2e-test')")
            for t in ("Beta", "Alpine", "Alpha"):
                pg.fill(i, t); pg.wait_for_selector("#cb-list [role=option]"); pg.press(i, "ArrowDown"); pg.press(i, "Enter")
            pg.fill(i, ""); pg.press(i, "ArrowDown"); pg.wait_for_selector("#cb-list [role=option]")
            assert opts() == ["Alpha", "Alpine", "Beta"], opts()      # last first
            pg.reload(); pg.wait_for_selector("#drop", timeout=120000); pg.evaluate(HOST)
            pg.focus(i); pg.press(i, "ArrowDown"); pg.wait_for_selector("#cb-list [role=option]")
            assert opts() == ["Alpha", "Alpine", "Beta"], "the history survives a reload: " + str(opts())
            pg.press(i, "ArrowDown"); pg.press(i, "Enter"); assert pg.input_value(i) == "Alpha", "a past text goes back in the field"
        step("the last texts of a field kind come back when the field is empty, after a reload too", history)
        def ten():
            pg.evaluate("localStorage.setItem('mzlab.combo.e2e-test', JSON.stringify(Array.from({length: 14}, (_, k) => 'T' + k)))")
            pg.fill(i, ""); pg.press(i, "ArrowDown"); pg.wait_for_selector("#cb-list [role=option]")
            assert len(opts()) == 10, len(opts())
        step("at most 10 texts are kept per kind", ten)
        def keys_offline():
            pg.evaluate("Object.defineProperty(window, 'localStorage', { value: { getItem() { throw new Error('no storage'); }, setItem() { throw new Error('no storage'); } }, configurable: true })")
            pg.fill(i, "al"); pg.wait_for_selector("#cb-list [role=option]"); pg.press(i, "ArrowDown"); pg.press(i, "Enter")
            assert pg.input_value(i) == "Alpha", "the page works without storage"
        step("without storage the field still works", keys_offline)
        def search_box_chip():
            pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in"); pg.fill("#pal-in", "C9H8O4")
            wait_for_js(pg, "document.querySelector('#paletta .combo-chip') && document.querySelector('#paletta .combo-chip').textContent.length > 0")
            assert pg.get_attribute("#pal-in", "role") == "combobox" and pg.get_attribute("#pal-l", "role") == "listbox"
            pg.fill("#pal-in", "zzqqxx"); wait_for_js(pg, "document.querySelector('#paletta .combo-line').hidden")
            pg.keyboard.press("Escape"); assert pg.evaluate("document.getElementById('paletta').hidden"), "Esc closes the whole search box"
        step("the search box shows what the text was read as and Esc closes it", search_box_chip)
        def question_dialog():
            pg.evaluate("document.getElementById('cb-host').remove()")
            pg.evaluate("""window.__ans = 'pending'; void ask('Group', '', { suggest: { rows: q => [{ name: 'Glucuronide', formula: 'GlcA', full: 'GlcA' }, { name: 'Glutathione', formula: 'GSH', full: 'GSH' }].filter(r => r.name.toLowerCase().startsWith(q.toLowerCase())),
              text: r => r.full, kind: 'e2e-ask' } }).then(v => { window.__ans = v; }); 0""")
            pg.wait_for_selector("#askdlg[open]"); pg.fill("#askin", "gl"); pg.wait_for_selector("#asksug li")
            assert pg.get_attribute("#askin", "role") == "combobox" and pg.get_attribute("#asksug", "role") == "listbox"
            def composing(key):
                assert pg.locator("#askin").evaluate("""(input, key) => {
                    const active = input.getAttribute("aria-activedescendant");
                    return input.dispatchEvent(new KeyboardEvent("keydown", {
                        key, isComposing:true, bubbles:true, cancelable:true
                    })) && input === document.activeElement && input.getAttribute("aria-activedescendant") === active;
                }""", key), key
                assert pg.input_value("#askin") == "gl" and pg.is_visible("#asksug") and pg.evaluate("window.__ans") == "pending"
            for key in ("ArrowDown", "ArrowUp", "Escape", "Enter"):
                composing(key)
            pg.press("#askin", "ArrowDown")
            composing("Enter")
            pg.press("#askin", "Enter")
            assert pg.input_value("#askin") == "GlcA" and pg.evaluate("window.__ans") == "pending" and pg.evaluate("document.getElementById('askdlg').open"), "a pick fills the field, the dialog stays"
            pg.press("#askin", "Enter"); wait_for_js(pg, "window.__ans === 'GlcA'")
            pg.evaluate("window.__ans = 'pending'; void ask('Group', '', { suggest: { rows: q => [{ name: 'Glucuronide', formula: 'GlcA', full: 'GlcA' }], text: r => r.full } }).then(v => { window.__ans = v; }); 0")
            pg.wait_for_selector("#askdlg[open]"); pg.fill("#askin", "gl"); pg.wait_for_selector("#asksug li")
            pg.press("#askin", "Escape"); assert pg.evaluate("document.getElementById('askdlg').open") and pg.input_value("#askin") == "gl", "the first Esc closes the list only"
            pg.press("#askin", "Escape"); wait_for_js(pg, "window.__ans === null")      # in a dialog the second Esc closes the dialog: everything closes with Esc
        step("the question dialog: a pick fills the field, the next Enter answers", question_dialog)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
