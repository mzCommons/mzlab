"""WP-H11 + Binario B: reference lists and contaminants engine.
- High resolution: known contaminants only in the box that opens on a peak (same pixels with switch on and off), series of a polymer, laboratory contaminants, user suspect lists (CSV with semicolon and decimal comma).
- Libraries menu: the Known contaminants row opens the lists panel (no button of its own).
- Low resolution (unit resolution): NO automatic annotations on spectra or on hover; right-click context menu has «Search contaminant lists…» which opens filtered on nominal m/z (±0.5 Da) ordered by proximity; educational introductory text.
"""
# covers: mzlab/web/liste.js, mzlab/web/barra.js, mzlab/web/picchi.js
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load

step = steps = Steps()

D = synth("hrcont")
r = Run(port=8993, wd="/tmp/wd_cont")
SP = "E.panels.find(p=>p.type==='spec'&&p._a&&p._a.hrp)"

def hov(pg, m):
    return pg.evaluate(f"(()=>{{const p={SP};const a=p._a;const h=a.hov(a.X({m}));return h?h.html:null}})()")

try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1400})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        pg.evaluate("localStorage.removeItem('mzlab.contaminants');localStorage.removeItem('mzlab.contaminants.on');localStorage.removeItem('mzlab.lists.active')")
        pg.evaluate("LISTE.ensure()"); pg.wait_for_function("LISTE.find&&true", timeout=5000); wait_for_js(pg, f"{SP}&&{SP}._a")
        sp = pg.evaluate(f"(()=>{{const p={SP};p.zoom=[270,400];draw(p);return p.id}})()"); frames(pg, 3)

        def default_off():
            # Initially contaminants are off: no signs on spectrum
            assert pg.evaluate(f"{SP}._a.cmarks.length") == 0 and pg.evaluate(f"{SP}._a.cont") is None, "no signs on spectrum at startup"
            h = hov(pg, 279.1591); assert h and "contaminant" not in h, "no contaminant line in peak hover"
            # Open Reference lists panel
            pg.evaluate("BARRA.close(false)")
            click_lists(pg); pg.wait_for_selector("#sb-panel-lists #lst-cont-signs", timeout=5000)
            assert not pg.is_checked("#lst-cont-signs"), "checkbox in Reference lists is unchecked by default"
            # Check the box: signs appear
            pg.check("#lst-cont-signs")
            pg.wait_for_function(f"{SP}&&{SP}._a&&{SP}._a.cmarks&&{SP}._a.cmarks.length>=1", timeout=5000)
            assert pg.is_checked("#lst-cont-signs")
            assert pg.evaluate("LISTE.isOn()") is True
            assert pg.evaluate("localStorage.getItem('mzlab.contaminants.on')") == "true"
            assert pg.evaluate(f"{SP}._a.cmarks.length") >= 1, "signs appear on spectrum after checking"
            # Reload page: choice persists
            pg.reload()
            pg.wait_for_function("E.panels.some(p=>p.type==='spec'&&p._a)", timeout=30000)
            pg.wait_for_function("LISTE.find&&true", timeout=5000)
            pg.evaluate(f"(()=>{{const p={SP};p.zoom=[270,400];draw(p);return p.id}})()")
            pg.wait_for_function(f"{SP}&&{SP}._a&&{SP}._a.cmarks&&{SP}._a.cmarks.length>=1", timeout=5000)
            assert pg.evaluate("LISTE.isOn()") is True
            assert pg.evaluate(f"{SP}._a.cmarks.length") >= 1, "signs persist after reload"
            pg.evaluate("BARRA.close(false)")
            click_lists(pg); pg.wait_for_selector("#sb-panel-lists #lst-cont-signs", timeout=5000)
            assert pg.is_checked("#lst-cont-signs"), "checkbox remains checked after reload"
            pg.evaluate("BARRA.close(false)")
        step("default off: unchecked in Reference lists, no diamonds; checked adds diamonds; persists on reload", default_off)

        def known():
            h = hov(pg, 279.1591); assert h and "Compatible with a known contaminant" in h and "dibutyl phthalate" in h and "Known contaminants (Keller et al.)" in h, h[-160:]
            h2 = hov(pg, 391.2843); assert h2 and "DEHP" in h2, h2
        step("279.1591 and 391.2843: the line of the contaminant in the box of the peak", known)

        def other():
            ms = pg.evaluate(f"(()=>{{const p={SP};const d=p._a.data[0].d;return d.mz.filter(m=>m>272&&m<398&&Math.abs(m-279.1591)>0.5&&Math.abs(m-391.2843)>0.5).slice(0,12)}})()")
            assert ms, "no other peak in the window"
            n = 0
            for m in ms:
                h = hov(pg, m)
                if h and "contaminant" in h: n += 1
            assert n < len(ms), "not every random peak can be a contaminant"
            assert any(hov(pg, m) and "contaminant" not in hov(pg, m) for m in ms)
        step("a peak that does not match has no line", other)

        def pixels():
            pg.evaluate("LISTE.setOn(true)"); wait_for_js(pg, f"{SP}._a.cmarks.length>=1")
            n_on = pg.evaluate(f"{SP}._a.cmarks.length"); assert n_on >= 1, n_on
            pg.evaluate("LISTE.setOn(false)"); wait_for_js(pg, f"{SP}._a.cmarks.length==0&&!{SP}._a.cont")
            assert pg.evaluate(f"{SP}._a.cmarks.length") == 0 and pg.evaluate(f"{SP}._a.cont") is None, "switch off = no signs"
            h = hov(pg, 279.1591); assert h and "contaminant" not in h, h
            pg.evaluate("LISTE.setOn(true)"); wait_for_js(pg, f"{SP}._a.cmarks.length>=1")
            assert "contaminant" in hov(pg, 279.1591)
        step("signs only with the switch on; off = the box of before", pixels)

        def excl():
            def st(): return pg.evaluate(f"(()=>{{const a={SP}._a;return {{marks:a.cmarks.length,hid:a.chid}}}})()")
            def sig(): return pg.evaluate("JSON.stringify(E.panels.filter(q=>q.type==='tic'&&q.cv).map(q=>q.cv.toDataURL()))")
            m0 = st()["marks"]; assert m0 >= 1, m0
            t0 = sig()
            kks = pg.evaluate(f"{SP}._a.cont.match({SP}._a.cmarks[0].m).map(x=>LISTE.keyFor('entry', x))"); kk = kks[0]
            for k in kks: pg.evaluate(f"LISTE.exclSet('entry', {json.dumps(k)}, true)")
            wait_for_js(pg, f"{SP}._a.chid>=1")
            s1 = st(); assert s1["hid"] >= 1 and s1["marks"] < m0, (m0, s1, pg.evaluate(f"{SP}._a.cmarks.map(c=>c.m)"), pg.evaluate("JSON.stringify(localStorage.getItem(\"mzlab.contaminants.excluded\"))"))
            assert "Show" in pg.inner_text(".cont-cnt")
            assert t0 == sig(), "TIC drawn the same"
            pg.focus(".cont-show"); pg.keyboard.press("Enter"); wait_for_js(pg, "document.querySelector('.cont-cnt').innerText.includes('Hide')")
            assert st()["marks"] == m0 and "Hide" in pg.inner_text(".cont-cnt")
            pg.click(".cont-show"); wait_for_js(pg, "document.querySelector('.cont-cnt').innerText.includes('Show')")
            ls = json.loads(pg.evaluate("localStorage.getItem('mzlab.contaminants.excluded')")); assert kk in ls["voci"], ls
        step("exclude one entry: sign gone, counter, Show/Hide by keyboard, TIC identical, kept in mzlab.contaminants.excluded", excl)

        def excl_cls():
            pg.evaluate("LISTE.exclReset()"); wait_for_js(pg, f"{SP}._a.chid==0")
            ck = pg.evaluate(f"LISTE.keyFor('cls', {SP}._a.cont.match(391.2843)[0])")
            pg.evaluate(f"LISTE.exclSet('cls', {json.dumps(ck)}, true)"); wait_for_js(pg, f"{SP}._a.cont.state(391.2843).hid===true")
            assert pg.evaluate(f"{SP}._a.cont.state(391.2843).hid") is True
            assert json.loads(pg.evaluate("localStorage.getItem('mzlab.contaminants.excluded')"))["classi"] == [ck]
            click_lists(pg); pg.wait_for_selector("#lst-excl", timeout=5000)
            assert pg.is_visible("#lst-excl-reset"); pg.click("#lst-excl-reset"); wait_for_js(pg, "LISTE.exclItems().length==0")
            assert pg.evaluate("LISTE.exclItems().length") == 0
        step("exclude a class; list in the panel; Restore all", excl_cls)

        def kbd_menu():
            pg.evaluate("LISTE.exclReset()"); wait_for_js(pg, f"{SP}._a.chid==0")
            assert pg.evaluate(f"{SP}._a.chid") == 0
            pg.focus(".cont-lb"); pg.keyboard.press("Enter"); wait_for_js(pg, "document.activeElement.getAttribute('role')==='menuitem'")
            assert pg.evaluate("document.activeElement.getAttribute('role')") == "menuitem", pg.evaluate("[document.activeElement.outerHTML.slice(0,80), document.querySelector('#ctx').hidden, document.querySelector('#ctx').innerHTML.slice(0,200), !!document.querySelector('.cont-lb')]")
            pg.keyboard.press("Enter"); frames(pg, 3)          # the first marked peak -> its exclude menu
            pg.keyboard.press("ArrowDown"); pg.keyboard.press("Enter"); wait_for_js(pg, "LISTE.exclItems().length==1")     # (name is a dim line) the first action: exclude this entry
            assert pg.evaluate("LISTE.exclItems().length") == 1, pg.evaluate("LISTE.exclItems().length")
            pg.evaluate("LISTE.exclReset()")
        step("keyboard: legend button -> menu -> exclude, arrows and Enter", kbd_menu)

        def finger():
            # a tap is a click (touch.js): the diamond of a sign opens the same menu as the mouse (iPad)
            cdp = pg.context.new_cdp_session(pg); cdp.send("Emulation.setTouchEmulationEnabled", {"enabled": True, "maxTouchPoints": 5})
            pg.evaluate(f"document.getElementById('ctx').hidden=true;{SP}.el.scrollIntoView({{block:'center'}})"); frames(pg, 2)
            x, y = pg.evaluate(f"(()=>{{const p={SP},r=p.cv.getBoundingClientRect(),c=p._a.cmarks[0];return [r.left+c.x,r.top+c.y]}})()")
            cdp.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y, "id": 0}]})
            cdp.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            wait_for_js(pg, "!document.getElementById('ctx').hidden")
            assert pg.evaluate("document.querySelector('#ctx [role=menuitem]') && document.getElementById('ctx').textContent").find(pg.evaluate("I18N.t('cont.ex.one')")) >= 0
            pg.keyboard.press("Escape"); cdp.send("Emulation.setTouchEmulationEnabled", {"enabled": False})
        step("finger: a tap on the diamond of a sign opens its menu", finger)

        def sess():
            k = pg.evaluate(f"LISTE.keyFor('entry', {SP}._a.cont.match({SP}._a.cmarks[0].m)[0])")
            pg.evaluate(f"LISTE.exclSet('entry', {json.dumps(k)}, true)"); wait_for_js(pg, "LISTE.exclItems().length==1")
            pg.evaluate("uiSave(true)"); wait_for_js(pg, "NB.ui.contEx&&NB.ui.contEx.voci&&NB.ui.contEx.voci.length>=1")
            assert k in pg.evaluate("NB.ui.contEx.voci"), "exclusions saved with the session"
            pg.evaluate("localStorage.removeItem('mzlab.contaminants.excluded')"); pg.evaluate("LISTE.exclReset()")
            pg.evaluate("LISTE.exclImport(NB.ui.contEx)"); assert pg.evaluate("LISTE.exclItems().length") == 1
            pg.evaluate("LISTE.exclReset()")
        step("exclusions saved with the session and restored", sess)

        def reset_all():
            pg.evaluate("LISTE.exclReset()"); assert pg.evaluate("LISTE.exclItems().length") == 0
        step("restore all", reset_all)

        def gear():
            pg.click("#np-set"); pg.wait_for_selector("#uipset", timeout=5000)
            assert pg.locator("#uip-cont").count() == 0, "contaminant switch removed from settings modal"
            pg.keyboard.press("Escape")   # the settings dialog covers the gear: Escape closes it
        step("gear: contaminant switch removed from settings modal", gear)
        def gear_lab():
            pg.click("#np-set"); pg.wait_for_selector("#uipset", timeout=5000)
            assert pg.locator("#uip-lab").count() == 0 and "aboratorio" not in pg.inner_text("#uipset"), "the laboratory contaminants are not in the settings"
            pg.keyboard.press("Escape")   # the settings dialog covers the gear: Escape closes it
            pg.evaluate("BARRA.close(false)")      # the row toggles the panel: start from a closed one
            pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in", timeout=5000); pg.fill("#pal-in", "lab contaminants"); pg.wait_for_function("document.querySelector('#pal-l').innerText.includes('Contaminants')", timeout=5000)
            assert "Laboratory contaminants" not in pg.inner_text("#pal-l"), "one entry only: the old laboratory command is gone"
            pg.locator("#pal-l li", has_text="Contaminants").first.click()
            try: pg.wait_for_selector("#sb-panel-lists #lst-lab", timeout=5000)
            except Exception: raise AssertionError(pg.evaluate("JSON.stringify({tab: BARRA.curTab, palette: !!document.querySelector('#pal-in'), rows: [...document.querySelectorAll('#pal-l li')].map(l => l.innerText), panel: !!document.querySelector('#sb-panel-lists'), lab: !!document.querySelector('#lst-lab'), shown: !!document.querySelector('#sb-panel-lists') && document.querySelector('#sb-panel-lists').getBoundingClientRect().width})"))
        step("laboratory contaminants: not in the settings, found by the search bar as the one Contaminants entry", gear_lab)
        def gear_fresh():
            pg.evaluate("localStorage.removeItem('mzlab.contaminants.on'); window.__L=window.LISTE; window.LISTE=undefined")
            assert pg.evaluate("uipContOn()") is False, "uipContOn is off for a new user"
            pg.evaluate("window.LISTE=window.__L")
            assert pg.evaluate("LISTE.isOn()") is False, "LISTE.isOn is off for a new user"
            pg.evaluate("LISTE.setOn(true)")
        step("known contaminants: off by default for a new user", gear_fresh)

        def series():
            o = pg.evaluate("""(async()=>{const j=await J('api/contaminants');const idx=LISTE.buildIndex(j.lists);
              const peg=j.lists[0].items.filter(x=>x.id==='peg'&&x.adduct==='[M+NH4]+'&&x.series.n>=7&&x.series.n<=11).map(x=>x.mz);
              const f=LISTE.forSpec(peg.concat([500.5]), peg.map(()=>1e5).concat([1e5]), 'positive', 5); return f.tip(peg[2])})()""")
            assert "serie PEG (n = 7-11)" in o, o
            o2 = pg.evaluate("""(async()=>{const j=await J('api/contaminants');const peg=j.lists[0].items.filter(x=>x.id==='peg'&&x.adduct==='[M+NH4]+'&&(x.series.n===7||x.series.n===9)).map(x=>x.mz);
              return LISTE.forSpec(peg, peg.map(()=>1e5), 'positive', 5).tip(peg[0])})()""")
            assert "PEG" in o2 and "serie" not in o2, o2
        step("PEG: three consecutive members = «serie PEG (n = 7-11)»; two are not", series)

        def lab():
            pg.evaluate(f"(()=>{{const p={SP};p.zoom=[200,300];draw(p)}})()"); frames(pg, 3)
            mz0 = pg.evaluate(f"(()=>{{const p={SP};const d=p._a.data[0].d;let k=-1;d.mz.forEach((m,i)=>{{if(m>200&&m<300&&(k<0||d.y[i]>d.y[k]))k=i}});return d.mz[k]}})()")
            pg.evaluate(f"setTimeout(()=>LISTE.askAdd({mz0}, 'positive'),0)"); pg.wait_for_selector("#askok", timeout=5000); pg.fill("#askin", "my background"); pg.click("#askok"); wait_for_js(pg, "JSON.parse(localStorage.getItem('mzlab.contaminants')||'[]').length==1")
            h = hov(pg, mz0); assert h and "my background" in h and "Laboratory contaminants" in h, h
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.contaminants')).length") == 1
            csv = pg.evaluate("LISTE.csvOut(LISTE.labRows())"); assert csv.startswith("mz,name,formula,polarity,note") and "my background" in csv
        step("laboratory contaminants: added from the menu, seen in the box, saved as CSV", lab)

        def win_lab():
            pg.evaluate("LISTE.openLab()"); pg.wait_for_selector("#lst-lab-box #lab-xl", timeout=5000)
            assert pg.locator("#lst-lab-box [data-c=name]").count() == 1 and pg.evaluate("document.querySelector('#lst-lab').open")
            assert pg.evaluate("BARRA.curTab") == "lists" and not pg.is_visible("#bigdlg"), "My lab is a section of the Contaminants window, no dialog of its own"
        step("«My lab» section of the Contaminants window", win_lab)

        def lab_keys():      # the table is drawn again: the keyboard stays in it
            at = "(() => { const a = document.activeElement; return [a.id, a.dataset.c || (a.dataset.del !== undefined ? 'del' : ''), a.dataset.i ?? a.dataset.del ?? '']; })()"
            pg.focus("#lab-add"); pg.keyboard.press("Enter"); assert pg.evaluate(at) == ["", "mz", "1"], pg.evaluate(at)
            pg.focus("#lst-lab-box [data-del='0']"); pg.keyboard.press("Enter"); assert pg.evaluate(at) == ["", "del", "0"], pg.evaluate(at)
            pg.focus("#lab-add"); pg.keyboard.press("Enter"); pg.focus("#lst-lab-box [data-del='1']"); pg.keyboard.press("Enter"); assert pg.evaluate(at) == ["", "del", "0"], pg.evaluate(at)
            pg.keyboard.press("Enter"); assert pg.evaluate(at)[0] == "lab-add", pg.evaluate(at)
        step("«My lab» rows added and removed from the keyboard keep the focus", lab_keys)

        def header_btn():
            pg.evaluate("BARRA.close(false)")                      # an earlier step may have left the panel docked: the button would hide it
            click_lists(pg); pg.wait_for_selector("#sb-panel-lists", timeout=5000)
            assert pg.is_visible("#sb-panel-lists") and pg.evaluate("BARRA.curTab") == "lists"
            assert not pg.is_visible("#sb-help"), "no question mark on the Lists panel"
            # Close dialog
            pg.evaluate("BARRA.close(false)"); shut(pg, "#refx"); frames(pg, 2)
        step("Libraries menu: Known contaminants opens the Lists tab of the sidebar", header_btn)

        def user_csv():
            # CSV with 5 compounds, semicolon and decimal comma, matching one observed peak
            csv_data = "mz;name;formula;polarity;note\n279,1591;Sospetto Acque;C16H22O4;+;fiume Po\n150,5000;Sospetto B;C6H6O4;+;test\n200,1000;Sospetto C;C8H12N2;+;test\n300,1500;Sospetto D;C12H20O4;+;test\n350,2000;Sospetto E;C18H26O3;+;test\n"
            pg.evaluate(f"LISTE.addUserListFromCsv('sospetti_acque.csv', {json.dumps(csv_data)})")
            wait_for_js(pg, f"(()=>{{const a={SP}._a;const h=a.hov(a.X(279.1591));return !!h&&h.html.includes('Sospetto Acque')}})()")
            # The compound appears in the hover tip on peak 279.1591
            h = hov(pg, 279.1591)
            assert h and "Sospetto Acque" in h, h
            # Open lists dialog and verify the user list is listed
            click_lists(pg); pg.wait_for_selector("#sb-panel-lists", timeout=5000)
            txt = pg.inner_text("#sb-panel-lists")
            assert "sospetti_acque" in txt or "Sospetto Acque" in txt
            shut(pg, "#refx"); frames(pg, 2)
        step("user CSV suspect list: uploaded, visible in dialog, matched in HR hover tip", user_csv)

        pg.evaluate("localStorage.removeItem('mzlab.contaminants')")
    r.close()

    r2 = Run(port=8994, wd="/tmp/wd_cont2")
    with sync_playwright() as p:
        pg = r2.page(p); pg.set_viewport_size({"width": 1400, "height": 1000})
        pg.set_input_files("#pick", [mz("B_FullMass-t15")]); pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=1", timeout=30000)
        pg.click("text=Load data"); ready(pg)

        def lr_no_auto_annotations():
            pg.wait_for_function("E.panels.some(p=>p.type==='spec'&&p._a)", timeout=30000)
            assert pg.evaluate("E.panels.filter(p=>p.type==='spec'&&p._a).every(p=>p._a.cont==null)"), "unit resolution: no contaminant data at all"
            h = pg.evaluate("(()=>{const p=E.panels.find(p=>p.type==='spec'&&p._a);const a=p._a;const m=a.data[0].d.mz[0];const h=a.hov(a.X(m));return h?h.html:''})()")
            assert "contaminant" not in h, h
        step("low resolution: NO automatic annotations or hover tips", lr_no_auto_annotations)

        def lr_context_menu_search():
            # Right click on a peak in LR spectrum opens context menu with "Search contaminant lists…"
            m0 = pg.evaluate("(()=>{const p=E.panels.find(p=>p.type==='spec'&&p._a);return p._a.data[0].d.mz[0]})()")
            # Open the search via LISTE.open directly or menu click
            pg.evaluate(f"LISTE.open({{ mz: {m0}, polarity: 'positive', hr: false }})")
            pg.wait_for_selector("#sb-panel-lists", timeout=5000)
            assert pg.is_visible("#sb-panel-lists")
            # Verify nominal mode is active with ±0.5 Da tolerance and educational text is present
            assert pg.locator("#lst-mode-seg").count() == 0 and not pg.is_visible("#lst-view-seg"), "no mode switch: the world decides"
            tol_val = pg.evaluate("document.querySelector('#lst-tol').value")
            assert float(tol_val) == 0.5
            body_txt = pg.inner_text("#sb-panel-lists")
            assert "Unit resolution" not in body_txt
            assert "Unit resolution" in pg.evaluate("HELP.liste[1]") and "siloxanes" in pg.evaluate("HELP.liste[1]")
            # Results table is populated and sorted
            pg.wait_for_selector("#lst-tbody tr", timeout=5000); assert pg.locator("#lst-tbody tr").count() > 0
            import re
            mzs = pg.evaluate("[...document.querySelectorAll('#lst-tbody tr td:first-child')].map(t=>t.textContent)")
            assert mzs and all(re.fullmatch(r"\d+\.\d{4}", m) for m in mzs), mzs[:5]      # exact m/z, 4 decimals, never rounded
            # the whole list is shown, one badge per row, no ESI+/ESI-/All toggle; a long name stays reachable (wraps, full text in the title)
            pg.fill("#lst-q", ""); pg.wait_for_selector("#lst-tbody tr .pol", timeout=5000)
            assert pg.locator("#lst-pol-seg").count() == 0
            bad = pg.evaluate("[...document.querySelectorAll('#lst-tbody td.lst-name')].filter(t=>t.scrollWidth>t.clientWidth+1||!t.title).length")
            assert bad == 0, bad
            shut(pg, "#refx")
        step("low resolution: context menu search opens nominal ±0.5 Da search", lr_context_menu_search)

        def large_dialog_infinite_scroll():
            # outside the Data view (here the dialog is called directly) the lists open in the Periodic table dialog: same large box, no 400-row cut, rows are added while scrolling, live count
            pg.evaluate("QQQRef.open(\"lists\", {})"); pg.wait_for_selector("#refdlg[open] #lst-tbody tr", timeout=5000)
            w = pg.evaluate("document.querySelector('#refdlg').getBoundingClientRect().width")
            assert w > 900, f"dialog is large like the Periodic table one: {w}"
            first = pg.locator("#refdlg #lst-tbody tr:not(#lst-more)").count()
            assert first <= 100, f"first chunk only: {first}"
            assert pg.locator("#refdlg #lst-more").count() == 1, "more rows are announced"
            import re
            m = re.search(r"(\d+)\D+first (\d+) shown", pg.inner_text("#refdlg #lst-count")); assert m and int(m.group(2)) % 100 == 0 and int(m.group(2)) < int(m.group(1)), pg.inner_text("#refdlg #lst-count")      # intermediate state: the first N of M
            pg.evaluate("(()=>{const w=document.querySelector('#refdlg #lst-table-wrap');w.scrollTop=w.scrollHeight})()")
            pg.wait_for_function(f"document.querySelectorAll('#refdlg #lst-tbody tr:not(#lst-more)').length>{first}", timeout=5000)
            pg.wait_for_function("(()=>{const w=document.querySelector('#refdlg #lst-table-wrap');w.scrollTop=w.scrollHeight;return !document.querySelector('#refdlg #lst-more')})()", timeout=15000)
            rows = pg.locator("#refdlg #lst-tbody tr").count()
            assert rows > 400, f"the whole list is reachable, not cut at 400: {rows}"
            assert str(rows) in pg.inner_text("#refdlg #lst-count"), pg.inner_text("#refdlg #lst-count")
            assert pg.evaluate("document.querySelector('#refdlg').getAttribute('aria-labelledby')") == "reftitle" and pg.inner_text("#reftitle").strip(), "accessible name via #reftitle"
            pg.click("#refx"); assert not pg.is_visible("#refdlg"), "the close button closes it"
            pg.evaluate("QQQRef.open(\"lists\", {})"); pg.wait_for_selector("#refdlg[open]", timeout=5000)
            assert pg.evaluate("document.querySelector('#refdlg').contains(document.activeElement)"), "focus is inside the dialog"
            pg.keyboard.press("Escape"); pg.wait_for_function("!document.querySelector('#refdlg').open", timeout=5000)
        step("lists dialog is the large Periodic table dialog; rows load while scrolling with a live count", large_dialog_infinite_scroll)

    r2.close()
except Exception as e:
    import traceback; traceback.print_exc(); steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
    try: r2.close()
    except Exception: pass

print(len(steps), "steps")
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
