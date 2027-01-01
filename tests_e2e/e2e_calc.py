"""Block C: the m/z calculator sits on top of Adducts & losses in Data and is a drop-down under its button in Drawing (no dark backdrop, graphs stay usable);
«Search» hands the value to the page; lower-case formulas; no '1 decimal' column or offset sentence."""
# covers: mzlab/web/calc-qui-ui.js, mzlab/web/calc-qui.js, mzlab/web/calc-qui-html.js, mzlab/web/calcola.js, mzlab/web/calc-addotti.js, mzlab/web/calc-addotti-html.js, mzlab/web/barra.js, mzlab/web/eventi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
def until(pg, js, t=10000): pg.wait_for_function(js, timeout=t)       # wait for the state the next assertion reads
SUM = "document.querySelector('#calcsum').innerText.replace(/ /g, '')"
r = Run(port=8879, wd="/tmp/wd79")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data"); ready(pg)
        def open_below():
            assert not pg.is_visible("#np-calc2"), "in Data the calculator lives in Adducts & losses"
            pg.click("#stbar [data-cmd=addloss]"); wait_for_js(pg, "window.BARRA.curTab === 'addloss' && BARRA.isOpen('calc') && !!document.querySelector('#calcin').offsetParent")
            assert pg.evaluate("document.querySelector('#sb-panel-addloss').contains(document.querySelector('#calcdlg'))")
            # In Disegno view, np-calc2 opens floating dropdown right under its button, not modal, >= 520px wide
            pg.click("#nav [data-v=draw]"); frames(pg, 3)
            pg.click("#np-calc2"); wait_for_js(pg, "!document.querySelector('#calcdlg').hidden"); frames(pg, 3)
            b = pg.evaluate("(()=>{const a=document.querySelector('#np-calc2').getBoundingClientRect(),c=document.querySelector('#calcdlg');const r=c.getBoundingClientRect();return {ab:a.bottom,ct:r.top,w:r.width,vis:!c.hidden,modal:c.matches(':modal')}})()")
            assert b["vis"] and not b["modal"] and 0 < b["ct"] - b["ab"] < 20 and b["w"] >= 520, b
            pg.click("#calcx"); wait_for_js(pg, "document.querySelector('#calcdlg').hidden")
            pg.click("#nav [data-v=data]"); frames(pg, 3)
            if not pg.evaluate("!!document.querySelector('#calcin').offsetParent"):    # the sidebar tab stays open across views: the button is a toggle
                pg.evaluate("BARRA.setTab('calc')"); wait_for_js(pg, "!!document.querySelector('#calcin').offsetParent")
        step("in Data opens sidebar tab, in Drawing opens right under its button >= 520 px wide", open_below)
        def usable():
            frames(pg, 3)               # docked next to the charts the calculator stays open while the student works on them
            c = pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='chrom'&&q.tab==='full'),r=p.cv.getBoundingClientRect();return {x:r.left+p._a.X(14.3),y:r.bottom-60}})()")
            pg.evaluate("window.scrollTo(0,0)")
            pg.mouse.click(c["x"], c["y"] if c["y"] < 700 else 400); wait_for_js(pg, "E.panels.find(q=>q.type==='chrom'&&q.tab==='full').cur != null"); frames(pg, 3)
            assert pg.evaluate("document.querySelector('#calcdlg').hidden") is False, "stays open while the student works on the graphs"
            assert pg.evaluate("E.panels.find(q=>q.type==='chrom'&&q.tab==='full').cur") is not None
        step("the graphs stay usable with the calculator open", usable)
        def lower():
            pg.fill("#calcin", "c14h13f4n3o2s"); until(pg, "document.querySelector('#calcsum').innerText.includes('interpreted as')")
            assert "interpreted as" in pg.inner_text("#calcsum") and "C14H13F4N3O2S" in pg.inner_text("#calcsum").replace(" ", "")
            pg.click("#calc-nl"); until(pg, "BARRA.curSub === 'adducts' && document.querySelector('#sb-panel-adducts').innerText.includes('364.1')")
            t = pg.inner_text("#sb-panel-adducts"); assert "364.1" in t and "364.07" not in t and "1 decimal" not in t and "spostato di qualche decimo" not in t, t
            pg.fill("#calcin", "C9h10Cl2n2O"); until(pg, SUM + ".includes('C9H10Cl2N2O')"); assert "C9H10Cl2N2O" in pg.inner_text("#calcsum").replace(" ", "")
            pg.fill("#calcin", "co"); until(pg, SUM + ".includes('CO')"); assert "CO" in pg.inner_text("#calcsum"), pg.inner_text("#calcsum")
        step("lower-case formula: interpreted line, no extra column / sentence", lower)
        def arithmetic():
            pg.evaluate("BARRA.setTab('calc')") if not pg.evaluate("!!document.querySelector('#calcin').offsetParent") else None
            pg.fill("#calcin", "364.4-194.2"); until(pg, "document.querySelector('#calcres').innerText.trim() === '170.2'")
            assert pg.inner_text("#calcres").strip() == "170.2" and not pg.evaluate("document.querySelector('#calcpad').hidden")
            assert pg.is_visible("#calc-nl") and pg.get_attribute("#calc-nl", "title")
            pg.fill("#calcin", "364,4 \u2212 194,2"); until(pg, "document.querySelector('#calcres').innerText.trim() === '170.2'"); assert pg.inner_text("#calcres").strip() == "170.2", pg.inner_text("#calcres")
            pg.fill("#calcin", "(229.1-171.2)*2"); until(pg, "document.querySelector('#calcres').innerText.trim() === '115.8'"); assert pg.inner_text("#calcres").strip() == "115.8"
            pg.click("#calc-nl"); until(pg, "(BARRA.curTab === 'addloss' && BARRA.curSub === 'losses') && !document.querySelector('#sb-panel-losses').hidden")
            assert pg.evaluate("(BARRA.curTab === 'addloss' && BARRA.curSub === 'losses') && !document.querySelector('#sb-panel-losses').hidden")
            assert pg.input_value("#calcin") == "(229.1-171.2)*2"         # «Search» only picks the tab: one field, left as typed
            pg.fill("#calcin", "96-66"); pg.keyboard.press("Enter"); until(pg, "document.querySelector('#calcin').value === '30'")
            pg.click("#al-t-adducts"); pg.click("#calc-nl"); until(pg, "BARRA.curSub === 'losses' && document.querySelector('#calcin').value === '30'")       # after «=» the difference still picks the losses
            pg.evaluate("CALC.tape.length = 0")
        step("a calculation: 364.4-194.2 = 170.2 (also with comma and the minus sign), «Search» picks the losses tab", arithmetic)
        def keypad():
            pg.fill("#calcin", ""); frames(pg, 2)
            for k in ("1", "+", "2"): pg.click(f"#calcpad [data-k='{k}']")
            until(pg, "document.querySelector('#calcres').innerText.trim() === '3'"); assert pg.inner_text("#calcres").strip() == "3"
            pg.click("#calcpad [data-k='=']"); until(pg, "document.querySelector('#calcin').value === '3'")
            assert pg.input_value("#calcin") == "3" and pg.locator("#calctape button").count() == 1 and "1 + 2" in pg.inner_text("#calctape")
        step("keypad: 1 + 2 = 3 and the tape", keypad)
        def keyboard():
            pg.fill("#calcin", ""); pg.click("#calcin"); pg.keyboard.type("5*4"); pg.keyboard.press("Enter"); until(pg, "document.querySelector('#calcin').value === '20'")
            assert pg.input_value("#calcin") == "20" and pg.locator("#calctape button").count() == 2, (pg.input_value("#calcin"), pg.locator("#calctape button").count())
            pg.keyboard.type("5"); assert pg.input_value("#calcin") == "5", "a digit after = starts a new calculation"
            pg.fill("#calcin", "Ans+1"); pg.keyboard.press("Enter"); until(pg, "document.querySelector('#calcin').value === '21'"); assert pg.input_value("#calcin") == "21", pg.input_value("#calcin")
            pg.locator("#calctape button").nth(2).click(); until(pg, "document.querySelector('#calcin').value === '3'"); assert pg.input_value("#calcin") == "3", "a row of the tape puts its result back in the field"
            for key, row, want in (("Enter", 2, "3"), (" ", 1, "20")):      # from the keyboard: Tab reaches the rows, Enter and Space recall
                pg.focus("#calcpad button:last-of-type")
                for _ in range(8):
                    pg.keyboard.press("Tab")
                    if pg.evaluate("document.activeElement.matches('#calctape button')"): break
                for _ in range(row): pg.keyboard.press("Tab")
                assert pg.evaluate("getComputedStyle(document.activeElement).outlineStyle") == "solid", "the focused row shows it"
                pg.keyboard.press(key); until(pg, f"document.querySelector('#calcin').value === '{want}'")
                assert pg.input_value("#calcin") == want, (key, pg.input_value("#calcin"))
            pg.keyboard.press("Escape"); until(pg, "document.querySelector('#calcin').value === ''"); assert pg.input_value("#calcin") == "" and not pg.evaluate("document.querySelector('#calcdlg').hidden"), "Esc clears first"
        step("keyboard: Enter = result, a new digit starts again, Ans, tape row, Esc clears", keyboard)
        def formula_hides_pad():
            pg.fill("#calcin", "C9H10Cl2N2O"); until(pg, "document.querySelector('#calcpad').hidden && !document.querySelector('#calc-nl').hidden")
            assert pg.evaluate("document.querySelector('#calcres').hidden") and pg.locator("#calcout .cadd-wrap").count() == 0, "docked: no table under the calculator, the page answers"
            pg.click("#calc-nl"); until(pg, "BARRA.curSub === 'adducts' && document.querySelector('#calcin').value === 'C9H10Cl2N2O' && !!document.querySelector('#sb-panel-adducts .cadd-wrap table')")
            pg.fill("#calcin", ""); until(pg, "!document.querySelector('#calcpad').hidden")
        step("a formula: no keypad, «Search» shows its adducts on the page", formula_hides_pad)
        VIS = "[...document.querySelectorAll('.cadd-wrap')].filter(w=>!!w.offsetParent)"       # the page and the Drawing drop-down each draw a table: only the visible one is read
        TXT = "[...document.querySelectorAll('.cadd-wrap')].filter(w=>!!w.offsetParent).flatMap(w=>[...w.querySelectorAll('tbody tr:not(.cmore)')]).map(tr=>[...tr.children].map(c=>c.textContent.replace(/\\s+/g,' ').trim()))"
        def table_rows():
            pg.fill("#calcin", "C13H26N4"); until(pg, "document.querySelector('#sb-panel-adducts').innerText.includes('C13H26N4') && document.querySelector('#sb-panel-adducts .cadd-wrap tbody tr')")
            rows = pg.evaluate(TXT); names = [x[0] for x in rows]
            assert names[:4] == ["[M+H]+", "[M+NH4]+", "[M+Na]+", "[M+K]+"], names
            assert rows[0][1] == "+1.0073" and rows[0][2] == "239.2" and rows[0][3] == "239", rows[0]
            assert [h.split()[0] for h in pg.evaluate("[...document.querySelectorAll('.cadd-wrap thead th')].map(t=>t.textContent)")][:4], "headers"
            assert pg.get_attribute(".cxic >> nth=0", "aria-label") == "XIC of [M+H]+ 239.2", pg.get_attribute(".cxic >> nth=0", "aria-label")
            t = pg.inner_text("#sb-panel-adducts"); assert "Clicca" not in t and "Click a row" not in t and pg.locator(".adnote").count() == 0, t[:300]
        step("C13H26N4: [M+H]+ 239.2 (unit resolution: one decimal), delta +1.0073, XIC button name, no descriptive text", table_rows)
        def polarity():
            pg.click("#al-ctl button[data-p='-1']"); pg.wait_for_function(f"(n => n.includes('[M+H]+') && n.includes('[M-H]-'))({TXT}.map(x => x[0]))")      # both polarities
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.calc.inline')).pol") == 0, "both remembered"
            pg.click("#al-ctl button[data-p='1']"); pg.wait_for_function("document.querySelector('#sb-panel-adducts .cadd-wrap tbody th').textContent.includes('[M-H]')")
            assert [x[0] for x in pg.evaluate(TXT)][:4] == ["[M-H]-", "[M+HCOO]-", "[M+CH3COO]-", "[M+Cl]-"]
            assert pg.get_attribute("#al-ctl button[data-p='-1']", "aria-pressed") == "true" and pg.get_attribute("#al-ctl button[data-p='1']", "aria-pressed") == "false"
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.calc.inline')).pol") == -1, "polarity remembered"
            pg.click("#sb-panel-adducts .cadd-more"); pg.wait_for_function(VIS + "[0].querySelectorAll('tbody tr').length > 6")
            assert "[2M-H]-" in [x[0] for x in pg.evaluate(TXT)]
            pg.click("#sb-panel-adducts .cadd-more")
            pg.click("#al-ctl button[data-p='1']"); pg.click("#al-ctl button[data-p='-1']"); pg.wait_for_function("document.querySelector('#sb-panel-adducts .cadd-wrap tbody th').textContent.includes('[M+H]')")
        step("ESI+ and ESI- toggle (both possible), remembered, More shows the rare adducts", polarity)
        def no_observed_field():
            assert pg.locator("#calcobs").count() == 0 and pg.locator("#al-ctl [data-r]").count() == 0, "no observed m/z field and no High/Low switch"
            assert pg.locator("#calcctl .cq-mode").count() == 0 and pg.locator("#calcqui .cq-t").count() == 0, "no resolution line and no «what can this be» heading"
            assert pg.get_attribute("#al-ctl .cq-ctl", "data-mode") in ("hr", "lr")
            pg.fill("#altol", "100000"); frames(pg, 25); pg.fill("#altol", "5")
        step("no observed m/z field, no High/Low switch; the tolerance field stays", no_observed_field)
        def typed_number():
            pg.fill("#calcin", "239.2230"); until(pg, "!document.querySelector('#sb-panel-adducts').innerText.includes('C13H26N4') && document.querySelector('#sb-panel-adducts .cadd-wrap tbody tr')")
            rows = pg.evaluate(TXT); assert rows[0][0] == "[M+H]+" and rows[0][-1] == "238.2", rows[0]
            assert pg.locator("#sb-panel-adducts .cxic").count() == 0, "no XIC without a formula"
        step("a typed number is the m/z looked up: M if this adduct", typed_number)
        def diffs():
            pg.fill("#calcin", "C13H26N4"); until(pg, "document.querySelector('#sb-panel-adducts').innerText.includes('C13H26N4') && document.querySelector('#cadd-diffs')")
            assert pg.get_attribute("#cadd-diffs", "open") is None, "closed by default"
            pg.click("#cadd-diffs summary"); pg.fill("#cadd-delta", "21.9819"); pg.wait_for_function("document.querySelector('#cadd-dres').textContent.includes('Na')")
            assert "Na" in pg.inner_text("#cadd-dres")
            delta = pg.locator("#cadd-delta")
            value, result = delta.input_value(), pg.inner_text("#cadd-dres")
            for negative in ("true", "false"):  # switch polarity and back
                pg.click("#al-ctl button[data-p='-1']")
                until(pg, f"{TXT}.some(row => row[0] === '[M-H]-') === {negative}")
                assert delta.is_visible() and delta.input_value() == value
                assert pg.inner_text("#cadd-dres") == result
            pg.fill("#cadd-delta", "5"); pg.wait_for_function("document.querySelector('#cadd-dres .muted')")
            pg.fill("#cadd-delta", ""); pg.click("#cadd-diffs summary")
        step("mass differences: closed by default, a delta between two peaks names the adduct pair", diffs)
        def menu():
            assert pg.locator("#stbar [data-cmd=addloss]").count() == 1 and pg.locator("#stbar [data-cmd=adducts], #stbar [data-cmd=losses], #np-ad, #np-nl").count() == 0, "one toolbar entry for Adducts & losses, no leftover old ones"
            pg.evaluate("BARRA.setTab('adducts')"); wait_for_js(pg, "(BARRA.curTab === 'addloss' && BARRA.curSub === 'adducts') && !document.querySelector('#sb-panel-adducts').hidden")
            pg.evaluate("BARRA.setTab('losses')"); pg.evaluate("QQQRef.open('ad')"); wait_for_js(pg, "BARRA.curTab === 'addloss' && BARRA.curSub === 'adducts'")      # the old «adducts» request of the references opens the Adducts tab
        step("the Adducts entry opens its panel, the references request too; no dead menu entry", menu)
        def xic_click():
            pg.fill("#calcin", "C13H26N4"); until(pg, "document.querySelector('#sb-panel-adducts').innerText.includes('C13H26N4') && document.querySelector('#sb-panel-adducts .cxic')")
            pg.click("#sb-panel-adducts .cadd-wrap button.cxic >> nth=1"); pg.wait_for_selector("#xic-mz", state="visible")
            assert "NH4" in pg.input_value("#xic-ad") or "NH4" in pg.inner_text("#xic-sum") or pg.input_value("#xic-mz"), "XIC window prefilled"
            pg.click("#xic-no")
        step("XIC button opens the XIC window", xic_click)
        def composition():
            qa = pg.evaluate("fetch('api/adduct_table').then(r=>r.json()).then(t=>t.rows.map(a=>[a.n,a.add,a.sub,a.k,a.z]))")
            js = pg.evaluate("QADD.map(a=>[a.n,a.add||'',a.sub||'',a.k,a.z])"); assert js == qa, [(a, b) for a, b in zip(js, qa) if a != b][:3] or (len(js), len(qa))
        step("the composition list of the page equals the Rust catalogue", composition)
        def narrow():
            pg.click("#nav [data-v=draw]"); frames(pg, 3)
            pg.click("#np-calc2"); wait_for_js(pg, "!document.querySelector('#calcdlg').hidden")        # the floating drop-down: same content as the sidebar tab
            pg.fill("#calcin", "C13H26N4"); pg.wait_for_selector(".cadd-wrap table >> visible=true")
            pg.set_viewport_size({"width": 320, "height": 800}); wait_for_js(pg, "innerWidth === 320"); frames(pg, 3)
            try:
                assert pg.evaluate("document.documentElement.scrollWidth <= window.innerWidth"), "no page-level horizontal scroll at 320 px"
                assert pg.evaluate("(()=>{const r=document.querySelector('#calcdlg').getBoundingClientRect();return r.left>=0&&r.right<=innerWidth})()"), "the calculator fits 320 px"
            finally:
                pg.set_viewport_size({"width": 1440, "height": 900}); wait_for_js(pg, "innerWidth === 1440"); frames(pg, 3)
                pg.click("#calcx")
                pg.click("#nav [data-v=data]"); frames(pg, 3)
        step("320 px: no horizontal scroll of the page", narrow)
        def closes():
            pg.click("#nav [data-v=draw]"); frames(pg, 3)
            pg.click("#np-calc2"); wait_for_js(pg, "!document.querySelector('#calcdlg').hidden")
            assert not pg.evaluate("document.querySelector('#calcdlg').hidden")
            pg.fill("#calcin", ""); pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('#calcdlg').hidden")
            assert pg.evaluate("document.querySelector('#calcdlg').hidden")
            pg.click("#nav [data-v=data]"); frames(pg, 3)
            assert pg.locator("#np-iso").count() == 0, "the Isotopes button is gone from the header"
        step("Esc closes the calculator; no Isotopes button in the header", closes)
        def xic_dlg():
            pg.evaluate("openXic(null,{})"); pg.wait_for_selector("#xic-mz", state="visible"); pg.fill("#xic-mz", "c14h13f4n3o2s"); wait_for_js(pg, "document.querySelector('#xic-sum').innerText.includes('interpreted as')")
            assert "interpreted as" in pg.inner_text("#xic-sum"), pg.inner_text("#xic-sum"); pg.click("#xic-no")
        step("XIC window too", xic_dlg)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
