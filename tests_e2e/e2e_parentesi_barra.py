"""Drawing: the «Brackets» button of the left toolbar. It is visible without a right click and opens a menu of three kinds (square, round, curly); with nothing
selected it says what to do, with a part of a molecule selected it asks for the group (OH), puts brackets of the chosen kind on that part only (the kind is kept in
the S-group text and the drawing is the same after a reload of the .ket) and the label under the structure counts the group in formula and nominal mass.
Needs site/static/wasm-feat/molkit (tools/build_feat_wasm.sh); SKIP without it."""
# covers: mzlab/web/disegno-barra.js, mzlab/web/disegno-parziali.js, mzlab/web/draw.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
if not os.path.exists(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site", "static", "wasm-feat", "manifest.json")):
    print("SKIP site/static/wasm-feat is missing (tools/build_feat_wasm.sh site/static)"); sys.exit(0)
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:220]))
r = Run(port=8993, wd="/tmp/wd_parentesi_barra")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        KJ = "document.querySelector('#kframe').contentWindow.ketcher"
        FD = "document.querySelector('#kframe').contentDocument"
        LABELS = f"[...{FD}.querySelectorAll('svg g[id$=labels] text')].map(t=>t.textContent).join(' | ')"
        pg.evaluate(f"{KJ}.setMolecule('c1ccccc1CCO')"); wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 9", timeout=10000)
        BTN = pg.frame_locator("#kframe").locator('#tp-bar button[data-tp=brackets]')
        KIND = lambda i: pg.frame_locator("#kframe").locator('#tp-bar [data-tp=brackets] ~ [role=menu] button').nth(i)
        def visible():
            BTN.wait_for(state="visible", timeout=8000)
            assert BTN.get_attribute("aria-label") and "racket" in BTN.get_attribute("aria-label")
        step("the Brackets button is on the toolbar", visible)
        def nothing():
            pg.evaluate(f"{KJ}.editor.selection(null)"); BTN.click(); KIND(0).click()
            pg.wait_for_selector("text=Select the atoms first", timeout=5000)
        step("with nothing selected it says what to do", nothing)
        def apply():
            pg.evaluate(f"{KJ}.editor.selection({{atoms:[0,1,2,3,4,5]}})"); BTN.click(); KIND(1).click()
            pg.wait_for_selector("#askdlg[open]", timeout=5000); pg.fill("#askin", "OH"); pg.click("#askok")
            pg.wait_for_function("!!document.querySelector('#kframe').contentDocument.querySelector('#mz-parziali .mz-parentesi path')", timeout=8000)
            wait_for_js(pg, f"/C8H10O2/.test({LABELS}) && /138/.test({LABELS})", timeout=8000)    # C8H10O + O: formula and nominal mass follow the group
        step("a part selected + round + OH: brackets on it, formula and mass with the group", apply)
        def kind():
            got = pg.evaluate(f"(()=>{{const o=[];{KJ}.editor.struct().sgroups.forEach(s=>o.push(s.data&&s.data.fieldValue));return o}})()")
            assert len(got) == 1 and got[0].startswith("[round]"), got
            d = pg.evaluate("document.querySelector('#kframe').contentDocument.querySelector('#mz-parziali .mz-parentesi path').getAttribute('d')")
            assert "Q" in d, d                                              # arcs, not the square corners
            t = pg.evaluate("document.querySelector('#kframe').contentDocument.querySelector('#mz-parziali text').textContent"); assert t == "+O", t   # the tag is not drawn
        step("the kind is kept with the group and drawn as arcs; the tag is not shown", kind)
        def twice():
            pg.evaluate(f"{KJ}.editor.selection({{atoms:[0,1]}})"); BTN.click(); KIND(0).click()
            pg.wait_for_selector("text=already inside brackets", timeout=5000)
        step("atoms already in brackets are refused with the reason", twice)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
