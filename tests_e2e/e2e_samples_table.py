# covers: mzlab/web/conversione.js, mzlab/web/samples-table.js
# e2e_samples_table: the sample table of Data (synthetic data) - headers with room (Time + its unit select, Size), file names not underlined, a header with only the count,
# ONE toolbar row (count, Columns, Groups, download, Remove all), the last column always in view (also in a narrow window), the download icon with a menu of the three formats,
# «Remove all files» with a confirmation, and «Back» right under the toolbar of the work area (no blank band, desktop and narrow)
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
NAMES = ["CBZ_t%d_MS2_180_251.mzML" % t for t in (0, 10, 15)]
r = Run(port=8872, wd="/tmp/wd_tabcamp")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1400, "height": 900})
        pg.set_input_files("#pick", [{"name": n, "mimeType": "application/octet-stream", "buffer": open(mz("B_FullMass-t%d" % t), "rb").read()} for n, t in zip(NAMES, (0, 10, 15))])
        frames(pg, 3); pg.click("text=Load data"); ready(pg)
        # two converted files (a real, valid mzML: the download checks it) make the download controls appear (the maker's files of the lab are converted on request)
        pg.evaluate("([n, b64]) => { n.forEach(x => CONV.files.set(x, new Blob([Uint8Array.from(atob(b64), c => c.charCodeAt(0))]))); S.adding = true; syncWork(); renderFiles(); window.scrollTo(0, 0); }", [NAMES[:2], __import__("base64").b64encode(open(mz("B_FullMass-t0"), "rb").read()).decode()]); frames(pg, 3)      # the one page, at the top (the button would scroll to the table)
        def head_count():
            assert pg.inner_text("#flist .samphead b").strip() == "3 samples", pg.inner_text("#flist .samphead b")
            assert "clicca" not in pg.inner_text("#flist .samptool")
            assert pg.evaluate("I18N.t('load.samples.head', {n: 24})") == "24 samples"
        step("the header says only the count", head_count)
        def one_row():
            mids = pg.evaluate("""[...document.querySelectorAll('#flist .samptool button, #flist .samptool summary')].filter(e => e.getBoundingClientRect().width > 0 && getComputedStyle(e).visibility !== 'hidden')
                .map(e => { const r = e.getBoundingClientRect(); return [e.id || e.textContent.trim(), (r.top + r.bottom) / 2]; })""")
            ids = [m[0] for m in mids]
            for k in ("colsbtn", "tb-by", "dlall", "rmall"): assert k in ids, (k, ids)
            assert max(m[1] for m in mids) - min(m[1] for m in mids) <= 3, mids
        step("count, Columns, Groups, download and Remove all are on ONE row", one_row)
        def headers_fit():
            bad = pg.evaluate("""[...document.querySelectorAll('#flist thead th')].filter(t => t.scrollWidth > t.clientWidth + 1 ||
                [...t.querySelectorAll('select')].some(s => s.getBoundingClientRect().right > t.getBoundingClientRect().right + 1)).map(t => t.innerText)""")
            assert not bad, bad
        step("no header is clipped (Time with its unit, Size)", headers_fit)
        def fits_1280():
            """At 1280 px nothing is cut and the table does not scroll, so the actions cover no column (#9063)."""
            pg.set_viewport_size({"width": 1280, "height": 900}); frames(pg, 3)
            cut = pg.evaluate("""[...document.querySelectorAll('#flist thead th, #flist tbody tr[data-nm] td')].filter(c => c.scrollWidth > c.clientWidth + 1).map(c => [c.cellIndex, c.innerText.slice(0, 20), c.scrollWidth, c.clientWidth])""")
            box = pg.evaluate("(() => { const b = document.querySelector('#flist .ldwrap'); return [b.clientWidth, b.scrollWidth]; })()")
            pg.set_viewport_size({"width": 1400, "height": 900}); frames(pg, 3)
            assert not cut and box[1] <= box[0], (cut, box)
        step("at 1280 px no header or cell is cut and the table does not scroll", fits_1280)
        def no_underline():
            for n in NAMES:
                d = pg.evaluate("n => getComputedStyle(document.querySelector('[data-open=\"' + n + '\"]')).textDecorationLine", n); assert d == "none", (n, d)
            assert NAMES[2][:-len(".mzML")] in pg.inner_text("#flist")
        step("file names are not underlined (the underscores read)", no_underline)
        def last_column():
            for w in (1400, 900, 600):
                pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 3)
                for sel in ("[data-rm]",):
                    ok = pg.evaluate("""s => { const f = document.getElementById('flist').getBoundingClientRect();
                        return [...document.querySelectorAll('#flist ' + s)].every(b => { const r = b.getBoundingClientRect(); return r.right <= f.right + 1 && r.left >= f.left && r.width >= 24 && r.height >= 24; }); }""", sel)
                    assert ok, (w, "the remove button is clipped", pg.evaluate("""s => { const f = document.getElementById('flist').getBoundingClientRect(); return [f.left, f.right, [...document.querySelectorAll('#flist ' + s)].map(b => { const r = b.getBoundingClientRect(); return [r.left, r.right, r.width, r.height]; })]; }""", sel))
            pg.set_viewport_size({"width": 1400, "height": 900}); frames(pg, 3)
        step("the × of every row is always in view (1400, 900, 600 px)", last_column)
        def tab_from_a_value():
            """Tab after a concentration goes to the next control and stays there: the table drawn again with the value kept no focus, and the next keys were lost."""
            row = pg.locator("#flist tr", has=pg.locator(f"[data-open='{NAMES[0]}']"))
            row.locator("select[data-k=type]").select_option("standard"); frames(pg, 3)
            box = pg.locator("#flist input[data-k=conc]").first; box.click(); box.fill("5"); box.press("Tab"); frames(pg, 4)
            assert pg.evaluate("n => ST.files.find(f => f.name === n).conc", NAMES[0]) == 5
            assert pg.evaluate("document.getElementById('flist').contains(document.activeElement)"), pg.evaluate("document.activeElement.outerHTML.slice(0, 200)")
            pg.locator("#flist tr", has=pg.locator(f"[data-open='{NAMES[0]}']")).locator("select[data-k=type]").select_option("sample"); frames(pg, 3)
        step("Tab out of a concentration keeps the focus in the table", tab_from_a_value)
        def menu():
            b = pg.locator("#flist [data-dl]").first; assert b.inner_text().strip() == "" and b.get_attribute("aria-label"), "icon only, with a name"
            b.click(); frames(pg, 2)
            assert pg.locator(".dlmenu button").all_inner_texts() == ["mzML", "mzML + Numpress", "MGF (MS/MS)", "mzPeak"], pg.locator(".dlmenu button").all_inner_texts()
            for key, fmt in (("End", "mzpeak"), ("ArrowDown", "standard"), ("ArrowUp", "mzpeak"), ("Home", "standard")):
                pg.keyboard.press(key)
                assert pg.locator(".dlmenu :focus").get_attribute("data-dlfmt") == fmt, key
            pg.keyboard.press("Escape"); frames(pg, 2); assert pg.locator(".dlmenu").count() == 0
            assert b.evaluate("el => el === document.activeElement")
            pg.click("#dlall"); frames(pg, 2); assert pg.locator(".dlmenu button").count() == 4
            pg.keyboard.press("Escape"); frames(pg, 2)
        step("the download icons open a menu with mzML, mzML + Numpress, MGF and mzPeak", menu)
        def tab_from_menu():
            for trigger in (pg.locator("#dlall"), pg.locator("#flist [data-dl]").first):
                for key in ("Tab", "Shift+Tab"):
                    trigger.press(key)
                    neighbor = pg.evaluate_handle("document.activeElement")
                    assert neighbor.evaluate("el => el !== document.body")
                    trigger.press("Enter")
                    pg.keyboard.press("End")
                    assert pg.locator(".dlmenu :focus").get_attribute("data-dlfmt") == "mzpeak"
                    pg.keyboard.press(key)
                    assert not pg.locator(".dlmenu").count()
                    assert trigger.get_attribute("aria-expanded") == "false"
                    assert neighbor.evaluate("el => el === document.activeElement"), (trigger, key)
        step("Tab and Shift+Tab leave each download menu in the trigger's tab order", tab_from_menu)
        def pick_numpress():
            pg.locator("#flist [data-dl]").first.click()
            with pg.expect_download(timeout=30000): pg.click(".dlmenu [data-dlfmt=smallest]")
            assert pg.evaluate("CONV.compression") == "smallest"
        step("a format of the menu saves with that compression", pick_numpress)
        def gap(w):
            pg.set_viewport_size({"width": w, "height": 900}); pg.evaluate("STATO.aggiunta(true, 'test'); applyView(); scrollTo(0, 0)"); frames(pg, 4)
            g = pg.evaluate("document.getElementById('backwork').getBoundingClientRect().top - document.getElementById('tools').getBoundingClientRect().bottom")
            assert 0 <= g < 40, (w, "blank band between the toolbar and «Back»", g)
        step("«Back» sits right under the toolbar (1400 px)", lambda: gap(1400))
        step("«Back» sits right under the toolbar (700 px)", lambda: gap(700))
        def remove_all():
            pg.set_viewport_size({"width": 1400, "height": 900}); frames(pg, 3)
            pg.click("#rmall"); pg.wait_for_selector("#askdlg[open]"); pg.click("#askno"); frames(pg, 3)
            assert pg.evaluate("E.files.every(f => !f.gone)"), "Cancel keeps the files"
            pg.click("#rmall"); pg.wait_for_selector("#askdlg[open]"); pg.click("#askok")
            wait_for_js(pg, "E.files.every(f => f.gone)", 30000)
        step("«Remove all files» asks first, Cancel keeps them, OK removes them all", remove_all)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
