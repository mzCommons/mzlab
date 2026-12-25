"""Prompt 2, block 3: the XIC window takes several ions (2 rows, + up to 10), m/z or formula in the same box, one panel with a trace per ion,
the file chosen in the window, the calculator shows only the adducts of the polarity of the files."""
# covers: mzlab/web/pannelli.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8879, wd="/tmp/wd79")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000})
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15"), mz("B_FullMass-t60")]); pg.wait_for_timeout(1000)
        pg.click("text=Load data"); ready(pg)
        XP = "E.panels.filter(p=>p.type==='xic')"
        rows = lambda: pg.locator("#xic-rows .xrw")
        # the bar button puts the new panel right under the selected chart, so it is not the last of E.panels: the new panel is the one that was not there
        NEW = f"{XP}.filter(p=>!window._xic0.includes(p))"
        def extract(): pg.evaluate(f"window._xic0={XP}.slice()"); pg.click("#xic-go"); ready(pg)
        def two():
            open_xic(pg); assert rows().count() == 2
            t = pg.inner_text("#xic-rows"); assert "Ion 1" in t and "Ion 2" in t and "optional" not in t, t
            pg.locator("#xic-rows input").nth(0).fill("194.2"); pg.locator("#xic-rows input").nth(1).fill("152"); pg.wait_for_timeout(300)
            s = pg.locator("#xic-rows .xr-sum").all_inner_texts(); print(s); assert "193.8 - 194.8" in s[0] and "151.8 - 152.8" in s[1], s
            extract(); assert pg.evaluate(f"{NEW}.map(p=>p.traces.length)") == [2]
        step("3.1: two ions -> one panel with two traces", two)
        def one():
            open_xic(pg); pg.locator("#xic-rows input").nth(0).fill("364"); pg.locator("#xic-rows input").nth(1).fill("")
            extract(); assert pg.evaluate(f"{NEW}.map(p=>p.traces.length)") == [1]
        step("3.1: row 2 empty -> only ion 1", one)
        def into_selected():
            pg.evaluate(f"setActive({XP}.find(p=>p.traces.length===1))"); ready(pg)
            open_xic(pg); pg.locator("#xic-rows input").nth(0).fill("500"); pg.locator("#xic-rows input").nth(1).fill("")
            extract(); t = pg.evaluate(f"[{NEW}.length, E.active.type, E.active.traces.length]"); assert t == [0, "xic", 2], t
            pg.evaluate("setActive(E.panels.find(p=>p.type==='chrom'))"); ready(pg)
        step("3.1: with an XIC panel selected the ion goes into that panel, no new panel", into_selected)
        def limit():
            open_xic(pg)
            for i in range(12): pg.click("#xic-add") if pg.locator("#xic-add").is_enabled() else None
            assert rows().count() == 10 and pg.locator("#xic-add").is_disabled()
            pg.locator("#xic-rows .xr-x").nth(3).click(); assert rows().count() == 9 and pg.locator("#xic-add").is_enabled()
            pg.click("#xic-no")
        step("3.1: up to 10 rows, × removes one", limit)
        def mixed():
            open_xic(pg); pg.locator("#xic-rows input").nth(0).fill("c14h13f4n3o2s"); pg.locator("#xic-rows input").nth(1).fill("300"); hold(pg, 1300)
            s = pg.locator("#xic-rows .xr-sum").all_inner_texts(); print(s); assert "363.8 - 364.8" in s[0] and "interpreted" in s[0] and "299.8 - 300.8" in s[1], s
            assert pg.locator("#xic-rows select").nth(0).is_visible() and not pg.locator("#xic-rows select").nth(1).is_visible(), "the adduct only for a formula"
            pg.click("#xic-no")
        step("3.1: formula and m/z in the same kind of box", mixed)
        def many_file():
            open_xic(pg)
            for v in ["100", "110", "120", "130"]:
                if pg.locator("#xic-rows .xrw").count() < 4: pg.click("#xic-add")
            ins = pg.locator("#xic-rows input")
            for i, v in enumerate(["100", "110", "120", "130"]): ins.nth(i).fill(v)
            pg.select_option("#xic-file", index=2); n = pg.evaluate("E.files[+document.querySelector('#xic-file').value].label")
            extract(); assert pg.evaluate(f"{NEW}.length") == 1
            hid = pg.evaluate(f"(()=>{{const p={NEW}[0];return Object.keys(p.hid).filter(k=>p.hid[k]).map(k=>+k.split('|')[1])}})()")
            ks = pg.evaluate("tabFiles('full').map(f=>f.k)"); print(n, hid, ks); assert len(set(hid)) == len(ks) - 1, (hid, ks)
        step("3.2: the file chosen in the window (the others are hidden in the panel)", many_file)
        TH = "[...document.querySelectorAll('.cadd-wrap tbody th')].map(t=>t.textContent.replace(/\\u2212/g,'-'))"
        def calc():
            pg.click("#stbar [data-cmd=addloss]"); pg.fill("#calcin", "C14H13F4N3O2S"); pg.wait_for_selector(".cadd-wrap tbody th")
            th = pg.evaluate(TH); print(th)
            assert any("[M+H]+" in t for t in th) and not any("[M-H]-" in t for t in th), th
            assert pg.get_attribute("#al-ctl button[data-p='1']", "aria-pressed") == "true" and pg.get_attribute("#al-ctl button[data-p='-1']", "aria-pressed") == "false"
            pg.click(".cadd-more"); pg.wait_for_function("document.querySelectorAll('.cadd-wrap tbody tr').length > 6")
            assert not any("[M-H]-" in t for t in pg.evaluate(TH)), "the polarity of the files stays: no negative adduct under the positive ones"
            pg.evaluate("BARRA.close(false)")
        step("3.4: the page shows only ESI+ adducts for positive files", calc)
        def neg():
            pg.click("#stbar [data-cmd=addloss]"); pg.fill("#calcin", "C14H13F4N3O2S"); pg.wait_for_selector(".cadd-wrap tbody th")
            pg.click("#al-ctl button[data-p='-1']")          # both polarities
            pg.wait_for_function("(t => t.includes('[M+H]+') && t.includes('[M-H]-'))([...document.querySelectorAll('.cadd-wrap tbody th')].map(t=>t.textContent.replace(/\\u2212/g,'-')).join(' '))")
            pg.click("#al-ctl button[data-p='1']")           # ESI- only
            pg.wait_for_function("[...document.querySelectorAll('.cadd-wrap tbody th')].every(t=>!t.textContent.includes('[M+H]+'))")
            th = pg.evaluate(TH); assert any("[M-H]-" in t for t in th) and not any("[M+Na]+" in t for t in th), th
            pg.click("#al-ctl button[data-p='1']"); pg.click("#al-ctl button[data-p='-1']"); pg.wait_for_function("document.querySelector('.cadd-wrap tbody th').textContent.includes('[M+H]')")
            assert any("[M+H]+" in t for t in pg.evaluate(TH)) and pg.get_attribute("#al-ctl button[data-p='1']", "aria-pressed") == "true" and pg.get_attribute("#al-ctl button[data-p='-1']", "aria-pressed") == "false"
            pg.evaluate("BARRA.close(false)")
        step("3.4: ESI- adds the negative adducts, ESI+ off leaves only them, back to ESI+", neg)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s_ in steps: print(" ", s_)
r.report()
