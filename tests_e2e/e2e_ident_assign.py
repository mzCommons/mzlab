"""Libraries tab, «Assign»: the candidate becomes the analyst's decision only on a click, with the level the rules propose (editable), a ✓ on its row, a card with the
2D structure, InChIKey and SMILES with copy buttons, and «Clear». The decision is logged. Synthetic library and file; no request leaves the site."""
# covers: mzlab/web/ident-assign.js, mzlab/web/libreria-registro.js
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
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
        def copy_failure():
            key = pg.locator("button[data-asg-cp=ik]")
            smiles = pg.locator("button[data-asg-cp=smiles]")
            assert key.inner_text() == "Copied"
            pg.evaluate("""() => {
                window.savedClipboard = navigator.clipboard;
                Object.defineProperty(navigator, 'clipboard', {value: {writeText: async () => {
                    throw new DOMException('Denied', 'NotAllowedError');
                }}, configurable: true});
            }""")
            key.click()
            assert key.inner_text() == "Copy failed", key.inner_text()
            pg.evaluate("Object.defineProperty(navigator, 'clipboard', {value: undefined, configurable: true})")
            smiles.click()
            assert smiles.inner_text() == "Copy failed", smiles.inner_text()
            pg.evaluate("Object.defineProperty(navigator, 'clipboard', {value: window.savedClipboard, configurable: true})")
            smiles.press("Enter")
            assert smiles.inner_text() == "Copied" and pg.evaluate("window.__cp") == [IK, SMI]
        step("a rejected or unavailable clipboard reports failure and a retry copies the SMILES", copy_failure)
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
        def evidence():
            """The tab gives the rules what «What is it?» gives them: the peaks of the entry, the entropy without weak noise, the charge; same level and same sign of the mass error."""
            short = [(80.05, 30.0), (120.08, 100.0), (150.09, 60.0)]; six = short + [(200.1, 45.0), (210.12, 33.0), (230.13, 38.0)]
            cases = {
                "2a": (300.1, 0, 300.101, "[M+H]+", short, short + [(95.02, 8.0), (107.05, 9.0), (133.03, 7.0), (171.02, 6.0), (188.1, 8.0)]),      # an entry of 3 peaks, all found
                "3a": (300.1, 0, 300.1, "[M+H]+", six, six + [(83.0 + 3.31 * i, 6.0) for i in range(48)]),      # weak noise lowers the entropy
                "5": (300.1, 2, 300.1, "[M+H]+", six, six),      # the file says 2+, the entry 1+
            }
            for want, (prec, z, lib, adduct, entry, peaks) in cases.items():
                pg.evaluate("async () => { for (const l of (await LIB.call('list')).libs) await LIB.call('remove', {id: l.id}); }")
                text = f"Name: Case\nPrecursorMZ: {lib}\nIon_mode: Positive\nPrecursor_type: {adduct}\nInChIKey: AAAAAAAAAAAAAA-UHFFFAOYSA-N\nNum Peaks: {len(entry)}\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in entry) + "\n\n"
                pg.evaluate("async t => { await LIB.call('add', {file: new File([t], 'case.msp')}); }", text)
                pg.evaluate("([peaks, prec, charge]) => { LIB.queryOf = () => ({peaks, prec, charge, pol: 1, f: E.files[E.cur], rt: 5.25}); }", [peaks, prec, z])
                pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#idn-go[aria-disabled=false]", timeout=15000)
                pg.click("#idn-go"); idle(); pg.wait_for_selector("#idn-lvl", timeout=15000)
                win = pg.evaluate("""async ([peaks, prec, charge]) => { const r = (await LIB.call('search', {peaks, prec, charge, pol: 1, tol: {v: 10, unit: 'ppm'}, frag: 0.01})).results; r.forEach(x => { x.nlib ??= x.mz.length; });
                    const a = LIB.assess(r.filter(x => x.charge_check !== 'mismatch')); return [a.proposed, a.why, r[0].dprec, r[0].ent]; }""", [peaks, prec, z])
                row = pg.inner_text("#idn-res tbody tr")
                assert win[0] == want and (pg.input_value("#idn-lvl") or "5") == want, (want, win, pg.input_value("#idn-lvl"))
                assert f"Δ {win[2]:.1f} ppm" in row and ("Charge mismatch" in row) == (z == 2), (row, win)
        step("the level and the mass error are those of «What is it?» for a short entry, weak noise and another charge", evidence)
        def stereo():
            """Two opposite stereoisomers are one compound of the answer: each row keeps the key and the SMILES of its own record, also in the session record."""
            iso = {"R": ("AAAAAAAAAAAAAA-BBBBBBBBBB-N", "C[C@H](O)C(=O)O"), "S": ("AAAAAAAAAAAAAA-CCCCCCCCCC-N", "C[C@@H](O)C(=O)O")}
            pg.evaluate("async () => { for (const l of (await LIB.call('list')).libs) await LIB.call('remove', {id: l.id}); }")
            text = "".join(f"Name: Iso {k}\nPrecursorMZ: 300.1\nIon_mode: Positive\nPrecursor_type: [M+H]+\nInChIKey: {ik}\nSMILES: {smi}\nNum Peaks: 4\n" + "\n".join(f"{m:.4f}\t{i if k == 'R' else i + 9:.1f}" for m, i in PEAKS) + "\n\n" for k, (ik, smi) in iso.items())
            pg.evaluate("async t => { await LIB.call('add', {file: new File([t], 'iso.msp')}); }", text)
            pg.evaluate("peaks => { LIB.queryOf = () => ({peaks, prec: 300.1, pol: 1, f: E.files[E.cur], rt: 5.25}); }", PEAKS)
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#idn-go[aria-disabled=false]", timeout=15000)
            pg.click("#idn-go"); idle(); pg.click("#idn-res button[data-g]"); pg.click("#idn-res tbody tr.alt")
            pg.wait_for_function("document.querySelector('#idn-asg').innerText.includes('CCCCCCCCCC')", timeout=5000)
            card = pg.inner_text("#idn-asg"); assert iso["S"][0] in card and iso["S"][1] in card and iso["R"][1] not in card, card
            pg.click("#idn-assign"); pg.wait_for_selector("#idn-asg-ok", timeout=5000)
            row = pg.evaluate("import(new URL('static/libreria-registro.js', location.href).href).then(m => JSON.parse(m.sessionLedger.exportRows().json).rows.pop())")
            assert (row["name"], row["inchiKey"], row["smiles"]) == ("Iso S", *iso["S"]), row
            assert row["evidenceScope"] == {"supported_resolution": "connectivity", "stereochemistry": "unconfirmed", "basis": "exact_ms2"}, row["evidenceScope"]
        step("a stereoisomer is assigned with its own key and SMILES, and the record says the stereochemistry is unconfirmed", stereo)
        step("nothing left the site", lambda: external and (_ for _ in ()).throw(AssertionError(external[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
