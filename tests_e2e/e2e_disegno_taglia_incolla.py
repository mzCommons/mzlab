"""Draw, the keyboard clipboard with real keys in every engine: Ctrl+C then Ctrl+V doubles the structure, Ctrl+X takes it out and Ctrl+V brings it back, and the internal
clipboard (right click, Paste) has it too. A SMILES or an InChI copied from a text box is drawn by Ctrl+V on the canvas. Firefox refuses the custom types Ketcher copies: nothing was copied, and a cut lost the structure (disegno-appunti.js plainItems).
A Ctrl+V pressed while the system clipboard is still writing the copy pastes that copy.
Run from the repo root: python3 tests_e2e/e2e_disegno_taglia_incolla.py"""
# covers: mzlab/web/disegno-appunti.js, mzlab/web/disegno-cerca.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:220]))
r = Run(port=free_port(), wd="/tmp/wd_disegno_taglia")
MOD = "ControlOrMeta"      # Ketcher takes Cmd on a Mac
W = "document.querySelector('#kframe').contentWindow"
ATOMS = f"{W}.ketcher.editor.struct().atoms.size"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        if BROWSER == "chromium": pg.context.grant_permissions(["clipboard-read", "clipboard-write"])      # headless Chromium refuses the clipboard without a prompt
        # `slowClip` ms before the system clipboard takes a copy, as on a busy computer
        pg.add_init_script("if (window.Clipboard && Clipboard.prototype.write) { const write = Clipboard.prototype.write; Clipboard.prototype.write = function (items) { return window.slowClip ? new Promise(r => setTimeout(r, window.slowClip)).then(() => write.call(this, items)) : write.call(this, items); }; }")
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        pg.evaluate(f"{W}.ketcher.addFragment('CCO')"); wait_for_js(pg, f"{ATOMS} === 3")
        b = pg.locator("#kframe").bounding_box(); x, y = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2
        SEL = f"(({W}.ketcher.editor.selection() || {{}}).atoms || []).length"
        def take(key, n, done):
            pg.mouse.click(x - 250, y + 200); wait_for_js(pg, f"{SEL} === 0")                         # an empty point: the keys go to the editor, and the selection seen next is the one of Ctrl+A
            for i in range(6):                                     # Ketcher takes the keys a moment after the structure or the selection changed, with no sign in the page: pressed again until it copies
                pg.keyboard.press(MOD + "+a"); wait_for_js(pg, f"{SEL} === {n}"); pg.keyboard.press(key)
                try: return wait_for_js(pg, done, timeout=1500)
                except Exception:
                    if i == 5: raise
        def drop(want, dx):
            pg.keyboard.press(MOD + "+v"); wait_for_js(pg, f"{ATOMS} === {want}", timeout=10000)
            pg.mouse.move(x + dx, y + 150); pg.mouse.click(x + dx, y + 150); pg.keyboard.press("Escape")
            assert pg.evaluate(ATOMS) == want, pg.evaluate(ATOMS)
        def cut():
            take(MOD + "+x", 3, f"{W}.__tpAppunti.has() && {ATOMS} === 0"); drop(3, 150)
        step("Ctrl+X takes the structure out, Ctrl+V brings it back", cut)
        def copy():
            pg.evaluate(f"{W}.ketcher.addFragment('N')"); wait_for_js(pg, f"{ATOMS} === 4")           # one atom more than the cut: an old clipboard would add 3
            # the counts line of the molfile on the system clipboard; WebKit lets only a user action read it
            take(MOD + "+c", 4, f"{SEL} === 0" if BROWSER == "webkit" else f"{W}.navigator.clipboard.readText().then(t => /\\n +4 +2 /.test(t))"); drop(8, -150)
        step("Ctrl+C puts a molfile on the clipboard, Ctrl+V adds the copy", copy)
        def busy():
            pg.evaluate(f"{W}.ketcher.editor.clear()"); wait_for_js(pg, f"{ATOMS} === 0")
            pg.evaluate(f"{W}.ketcher.addFragment('CCCCC')"); wait_for_js(pg, f"{ATOMS} === 5")
            pg.evaluate(f"{W}.slowClip = 800")          # the clipboard still holds the 4 atoms copied above
            try: take(MOD + "+x", 5, f"{W}.__tpAppunti.has() && {ATOMS} === 0"); drop(5, 150)
            finally: pg.evaluate(f"{W}.slowClip = 0")
        if BROWSER == "chromium": step("Ctrl+V pressed before the system clipboard has the cut brings that cut back", busy)      # WebKit refuses a write made later than the key
        def types():
            # in Firefox the molfile is there at once and the other types a moment later, when they have been read: a loaded machine takes longer than the steps above
            try: wait_for_js(pg, f"Object.keys({W}.__tpAppunti.types()).some(k => k.includes('ket'))", timeout=10000)
            except TimeoutError: pass
            t = pg.evaluate(f"{W}.__tpAppunti.types()"); assert "text/plain" in t and any("ket" in k for k in t), t
        step("the internal clipboard keeps every type, the KET included", types)
        def text():
            for t, n in (("c1ccccc1O", 7), ("InChI=1S/CH4O/c1-2/h2H,1H3", 2)):
                pg.evaluate(f"{W}.ketcher.editor.clear()"); wait_for_js(pg, f"{ATOMS} === 0")
                pg.fill("#ex-smi", t); pg.focus("#ex-smi"); pg.keyboard.press(MOD + "+a"); pg.keyboard.press(MOD + "+x")      # a real copy, as from another program
                pg.mouse.click(x - 250, y + 200); drop(n, 0)
        step("a SMILES and an InChI copied as text are drawn by Ctrl+V on the canvas", text)
finally:
    r.close()
for s in steps: print(" ", s)
bad = [s for s in steps if s[1] != "ok"]
print("FAIL" if bad else "OK")
sys.exit(1 if bad else 0)
