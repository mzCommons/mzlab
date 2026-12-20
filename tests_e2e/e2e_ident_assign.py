"""Libraries tab, «Assign»: the candidate becomes the analyst's decision only on a click, with the level the rules propose (editable), a ✓ on its row, a card with the
2D structure, InChIKey and SMILES with copy buttons, and «Clear». The decision is logged. Synthetic library and file; no request leaves the site."""
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ident_assign.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " | ")[:400]))
D = synth("identassign")
r = Run(port=8991, wd="/tmp/wd_identassign")
PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0, 60.0), (210.0, 40.0)]
IK, SMI = "RZVAJINKPMORJF-UHFFFAOYSA-N", "CC(=O)Nc1ccc(O)cc1"
msp = f"Name: Parent\nPrecursorMZ: 300.1\nIon_mode: Positive\nPrecursor_type: [M+H]+\nInChIKey: {IK}\nSMILES: {SMI}\nFormula: C8H9NO2\nNum Peaks: 4\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in PEAKS) + "\n\n"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        external = []
        pg.on("request", lambda q: external.append(q.url) if not q.url.startswith(("http://127.0.0.1", "http://localhost", "data:", "blob:")) else None)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        def idle(): pg.wait_for_function("document.querySelector('#idn-res').getAttribute('aria-busy') === 'false'", timeout=20000)
        def setup():
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'parent.msp')}) })(%s)" % json.dumps(msp))
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: 300.1, pol: 1, f: E.files[E.cur], rt: 5.25})" % json.dumps(PEAKS))
            pg.evaluate("window.__cp = []; Object.defineProperty(navigator, 'clipboard', {value: {writeText: async v => { window.__cp.push(v); }}, configurable: true})")
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000); idle()
        step("a search finds the candidate; nothing is assigned yet", lambda: (setup(), (pg.locator("#idn-asg-ok").count() == 0 and "✓" not in pg.inner_text("#idn-res tbody tr")) or (_ for _ in ()).throw(AssertionError("assigned by itself"))))
        def card():
            t = pg.inner_text("#idn-asg"); assert IK in t and SMI in t, t
            pg.wait_for_selector("#idn-mol svg", timeout=20000)
            pg.click("button[data-asg-cp=ik]"); assert pg.evaluate("window.__cp") == [IK], pg.evaluate("window.__cp")
        step("the card shows the 2D structure, the InChIKey and the SMILES; copy puts the InChIKey on the clipboard", card)
        def assign():
            opts = pg.locator("#idn-lvl option").all_inner_texts(); assert opts and opts[0] == "No level", opts
            prop = pg.input_value("#idn-lvl"); assert prop, "the rules propose a level for the best candidate"
            pg.click("#idn-assign"); pg.wait_for_selector("#idn-asg-ok", timeout=5000)
            assert "Parent" in pg.inner_text("#idn-asg-ok") and pg.inner_text("#idn-res tbody tr th").lstrip().startswith("✓"), pg.inner_text("#idn-asg-ok")
            o = pg.evaluate("NB.ops.filter(o => o.op.startsWith('library_assign')).pop()"); assert o["op"] == "library_assign" and o["ik"] == IK and o["level"] == prop and o["proposed"] == prop, o
        step("Assign records the decision with the proposed level, marks the row ✓ and logs it", assign)
        def change():
            pg.select_option("#idn-lvl", ""); pg.click("#idn-assign"); pg.wait_for_selector("#idn-asg-ok", timeout=5000)
            assert "no level" in pg.inner_text("#idn-asg-ok"), pg.inner_text("#idn-asg-ok")
            o = pg.evaluate("NB.ops.filter(o => o.op.startsWith('library_assign')).pop()"); assert o["level"] == "" and o["proposed"], o
        step("the user changes the level to none and assigns again; the proposal is kept in the log", change)
        def clear():
            pg.click("#idn-asg-clear"); pg.wait_for_function("!document.querySelector('#idn-asg-ok')", timeout=5000)
            assert not pg.inner_text("#idn-res tbody tr th").lstrip().startswith("✓") and pg.evaluate("NB.ops.filter(o => o.op.startsWith('library_assign')).pop().op") == "library_assign_clear"
        step("Clear removes the assignment and the ✓", clear)
        step("nothing left the site", lambda: external and (_ for _ in ()).throw(AssertionError(external[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
