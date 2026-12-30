"""One form for the isotope pattern (iso-form.js): the right-click entry opens it as a small window on a unit-resolution spectrum and on a high-resolution one,
Enter draws, the keyboard alone is enough, the Bench tab shows the same form and writes the same state, the last formula is proposed again. Synthetic files only."""
# covers: mzlab/web/iso-form.js, mzlab/web/spettro.js, mzlab/web/banco.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
step = steps = Steps()
D = synth("isoform")
LR = "C20H13NO6"                       # invented: its [M+H]+ falls on the 364 cluster of the synthetic Full Scan
SPEC = "E.panels.find(p=>p.type==='spec'&&p._a)"
F = "#isodlg [data-k=f]"
r = Run(port=8975, wd="/tmp/wd_isoform")
try:
    with sync_playwright() as p:
        pg = None
        def open_file(name, n):                               # a fresh browser per file: the page would reopen the files of the visit before
            global pg
            if pg: r.b.close()
            pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000}); pg.set_input_files("#pick", [str(D / name)])
            wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=1"); pg.click("text=Load data"); wait_for_js(pg, f"E.files.length>={n}"); ready(pg)
            pg.evaluate(f"(()=>{{const p={SPEC};p.r0=14.25;p.r1=14.35;return draw(p)}})()"); ready(pg)
        def from_menu():
            pg.evaluate(f"(()=>{{const p={SPEC},a=p._a;AZIONI.run('spec.iso',{{view:'spec',p,a,m:a.data[0].d.mz[0],has:true,pol:1,lab:'',px:300,py:200,e:{{clientX:300,clientY:200,preventDefault(){{}}}}}})}})()")
            pg.wait_for_selector("#isodlg[open]"); wait_for_js(pg, "document.activeElement === document.querySelector('" + F + "')")
        state = lambda: pg.evaluate(f"(()=>{{const i={SPEC}.iso;return i&&JSON.stringify(Object.keys(i).sort().map(k=>[k,i[k]]))}})()")
        def lr_enter():
            open_file("B_FullMass-t0.mzML", 1); from_menu()
            box = pg.evaluate("(r=>[r.left,r.top])(document.querySelector('#isodlg').getBoundingClientRect())"); assert abs(box[0] - 300) < 2 and abs(box[1] - 200) < 2, box      # at the click
            assert pg.locator("#isodlg [data-k=rm]").count() == 0 and pg.locator("#isodlg [data-k=rep]").count() == 0, "no high-resolution field at unit resolution"
            assert pg.input_value("#isodlg [data-ad]") == "[M+H]+"                 # the adduct of the polarity of the file, shown
            pg.keyboard.type(LR); pg.keyboard.press("Enter")
            wait_for_js(pg, f"!document.querySelector('#isodlg').open && !!{SPEC}.iso"); ready(pg)
            i = pg.evaluate(SPEC + ".iso"); assert i["formula"] == LR and i["ad"] == "[M+H]+" and i["view"] == "overlay", i
            assert pg.evaluate(f"{SPEC}._a.isoLbls.length") >= 2
        step("unit resolution: right click, small window at the click, type and Enter draws", lr_enter)
        def keyboard():
            from_menu(); assert pg.input_value(F) == LR, "the formula drawn is proposed again"
            pg.keyboard.press("Tab"); assert pg.evaluate("document.activeElement.matches('#isodlg [data-ad]')")
            pg.keyboard.press("Tab"); pg.keyboard.press("Tab"); assert pg.evaluate("document.activeElement.matches('#isodlg [data-k=view]')"), pg.evaluate("document.activeElement.outerHTML.slice(0,80)")
            pg.keyboard.press("ArrowDown"); assert pg.input_value("#isodlg [data-k=view]") == "mirror"
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#isodlg').open")
            assert pg.evaluate(SPEC + ".iso.view") == "overlay", "Esc closes without changing the pattern"
        step("keyboard only: Tab walks the fields, Esc closes and changes nothing", keyboard)
        def subscript_paste():
            from_menu()
            pg.fill(F, "")
            pg.keyboard.type("C₆H₁₂O₆")
            pg.keyboard.press("Control+a")
            pg.keyboard.press("Control+c")
            pg.keyboard.press("Backspace")
            pg.keyboard.press("Control+v")
            wait_for_js(pg, f"document.querySelector('{F}').value === 'C₆H₁₂O₆'")
            assert pg.locator(F).evaluate("el => el.selectionStart === el.value.length && el.selectionEnd === el.value.length")
            pg.keyboard.type("+Na")
            pg.keyboard.press("Enter")
            wait_for_js(pg, "!document.querySelector('#isodlg').open")
            ready(pg)
            ion = pg.evaluate(SPEC + ".iso")
            assert ion["formula"] == "C6H12O6" and ion["ad"] == "[M+Na]+", ion
        step("subscript counts survive copy and paste, then Enter reads the formula and adduct", subscript_paste)
        def charged_and_last():
            from_menu(); pg.fill(F, "C10H14N+"); pg.click("#isodlg [data-k=go]"); wait_for_js(pg, f"!document.querySelector('#isodlg').open"); ready(pg)
            i = pg.evaluate(SPEC + ".iso"); assert i["formula"] == "C10H14N" and i["ad"] == "[M]+", i
            from_menu(); pg.click("#isodlg [data-k=off]"); wait_for_js(pg, f"!document.querySelector('#isodlg').open && !{SPEC}.iso")
            from_menu(); assert pg.input_value(F) == "C10H14N" and pg.input_value("#isodlg [data-ad]") == "[M]+", "the last pattern of the panel is proposed again"
            pg.fill(F, "zz not a formula"); pg.click("#isodlg [data-k=go]"); wait_for_js(pg, "document.querySelector('#isodlg [data-k=msg]').textContent.length > 0")
            assert pg.evaluate("document.querySelector('#isodlg').open") and pg.evaluate(SPEC + ".iso") is None
            pg.click("#isodlg [data-k=x]")
        step("an ion written with its charge; Remove; the last pattern comes back; an error stays in the form", charged_and_last)
        def adduct_after():
            from_menu(); pg.fill(F, "C6H12O6+Na"); pg.click("#isodlg [data-k=go]"); wait_for_js(pg, "!document.querySelector('#isodlg').open"); ready(pg)
            i = pg.evaluate(SPEC + ".iso"); assert i["formula"] == "C6H12O6" and i["ad"] == "[M+Na]+", i      # the reader splits formula and adduct
            from_menu(); pg.click("#isodlg [data-k=off]"); wait_for_js(pg, f"!document.querySelector('#isodlg').open && !{SPEC}.iso")
        step("an adduct written after the formula is read by the reader", adduct_after)
        def a11y():
            from_menu(); ax = axe_path()
            if ax:
                pg.add_script_tag(path=ax); res = pg.evaluate("axe.run(document.querySelector('#isodlg'),{resultTypes:['violations']})")
                bad = [v["id"] for v in res["violations"] if v["impact"] in ("serious", "critical")]; assert not bad, bad
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#isodlg').open")
        step("axe: no serious violation in the form", a11y)
        def palette_lr():
            # unit resolution: the palette's «Isotope simulation» opens the same form, centred, on the active spectrum; no Bench tool in the bar
            pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])"); pg.keyboard.type("isotope simulation")
            wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Isotope simulation')")
            row = pg.evaluate("(()=>{const r=[...document.querySelectorAll('#pal-l [role=option]')].find(o=>o.innerText.startsWith('Isotope simulation'));return r&&[r.id,r.getAttribute('aria-disabled'),r.innerText]})()")
            assert row and row[1] != "true" and "Only with high-resolution" not in row[2], row
            pg.click("#" + row[0]); pg.wait_for_selector("#isodlg[open]")
            box = pg.evaluate("(r=>[r.left+r.width/2,r.top+r.height/2])(document.querySelector('#isodlg').getBoundingClientRect())"); assert abs(box[0] - 700) < 10 and abs(box[1] - 500) < 10, box
            # «scan» (Scan header, Scan list) is in the bar of a low-resolution file since #5844: only the Bench tools stay out
            seen = pg.evaluate("[...document.querySelectorAll('#stbar [data-cmd],#stbar [data-cmd-main]')].filter(b=>b.offsetParent).map(b=>b.dataset.cmd||b.dataset.cmdMain)")
            assert pg.evaluate("BARRA.curTab") != "iso" and not {"form", "cmp", "iso"} & set(seen), seen
            pg.keyboard.press("Escape"); wait_for_js(pg, "!document.querySelector('#isodlg').open")
        step("unit resolution: the palette command opens the form, centred", palette_lr)
        def from_table():
            # the periodic table's «Build a formula» → «On spectrum»: the dialog closes, the pattern is drawn and zoomed on, one undo step
            pg.evaluate(f"(()=>{{const p={SPEC};COMMANDS.run('spec.isotopes',p,()=>{{p.iso=null;p.zoom=null}});return draw(p)}})()"); ready(pg)
            pg.evaluate("QQQRef.open('pt')"); wait_for_js(pg, "document.querySelectorAll('#refbody .pt-c').length >= 118")
            assert pg.get_attribute("#pt-spec", "aria-disabled") == "true" and pg.get_attribute("#pt-spec", "title") == "Build a formula first"
            pg.fill("#pt-f", LR); pg.select_option("#pt-ion", "[M+H]+"); wait_for_js(pg, "document.querySelector('#pt-spec').getAttribute('aria-disabled') === 'false'")
            pg.click("#pt-spec"); wait_for_js(pg, f"!document.querySelector('#refdlg').open && !!{SPEC}.iso"); ready(pg)
            i = pg.evaluate(SPEC + ".iso"); assert i["formula"] == LR and i["ad"] == "[M+H]+", i
            f = pg.evaluate(SPEC + "._isoFit.val[0].fit"); assert pg.evaluate(SPEC + ".zoom") == [f["window"]["mz0"], f["window"]["mz1"]]
            pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(SPEC + ".iso") is None, "one undo step"
            # with the m/z of the whole ion: the engine's filled ion, written as the neutral molecule of [M+H]+
            pg.evaluate("QQQRef.open('pt')"); wait_for_js(pg, "!!document.querySelector('#pt-f')")
            pg.fill("#pt-f", "C6"); pg.fill("#pt-mass", "364"); wait_for_js(pg, "document.querySelector('#pt-info').textContent.includes('rest filled in')")
            wait_for_js(pg, "document.querySelector('#pt-spec').getAttribute('aria-disabled') === 'false'")
            pg.click("#pt-spec"); wait_for_js(pg, f"!document.querySelector('#refdlg').open && !!{SPEC}.iso"); ready(pg)
            f = pg.evaluate(SPEC + "._isoFit.val[0].fit"); assert f["adduct"] == "[M+H]+" and abs(f["sticks"][0]["mz_theo"] - 364) < 0.5, f["sticks"][0]
        step("periodic table: «On spectrum» draws the formula built there, also from a total m/z", from_table)
        def hr_same():
            open_file(ds.HR_NAMES["exploris"], 2); from_menu()
            assert pg.locator("#isodlg [data-k=rm]").count() == 1 and pg.locator("#isodlg [data-k=rep]").count() == 1, "high resolution: width and Replace are in the form"
            assert pg.evaluate("document.querySelector('#isodlg .isomore>summary').getBoundingClientRect().height") >= 24, "More is a target of 24 px"
            pg.click("#isodlg .isomore>summary")
            assert pg.get_by_role("textbox", name="Resolution value", exact=True).count() == 1 and pg.get_by_role("combobox", name="Resolution", exact=True).count() == 1, "the list and the number each have a name"
            pg.fill(F, ds.HR_PARENT); pg.keyboard.press("Enter"); wait_for_js(pg, f"!document.querySelector('#isodlg').open && !!{SPEC}.iso"); ready(pg)
            a = state(); pg.evaluate(f"(()=>{{const p={SPEC};p.iso=null;p.isoLast=null;p.zoom=null;return draw(p)}})()"); ready(pg)
            pg.evaluate(f"setActive({SPEC}); BARRA.setTab('iso')"); pg.wait_for_selector("#hri-body [data-k=f]")
            assert pg.evaluate("[...document.querySelectorAll('#isodlg .isoform [data-k]')].map(e=>e.dataset.k).join()==[...document.querySelectorAll('#hri-body [data-k]')].map(e=>e.dataset.k).join()"), "the same form in the drawer"
            pg.fill("#hri-f", ds.HR_PARENT); pg.click("#hri-go"); wait_for_js(pg, f"!!{SPEC}.iso"); ready(pg)
            assert state() == a, (state(), a)
        step("high resolution: the same form from the right click and in the Bench tab, the same state", hr_same)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
