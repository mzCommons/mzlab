"""Statistica, «Kendrick mass defect» and «PFAS» (high resolution only): the sections exist in HR and not in LR, a PFAS-like series of CF2 homologues shows as ONE candidate
series with its evidence, unrelated ions stay out, a click opens XIC and profile, the plot has its table, another unit regroups, the saved parameters come back.
PFAS section: the candidate formula (with fluorine) and MD/C against m/C of every ion, the diagnostic fragments and losses of the MS2 that selected it (counted as
evidence, never a label), unrelated ions have none, the plot has its table, a click opens the XIC and the MS2 scan."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds
step = steps = Steps()
def load(pg, files, n):
    pg.set_input_files("#pick", [str(f) for f in files])
    pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length>={len(files)}", timeout=120000); pg.wait_for_timeout(1500)
    open_first(pg)
    pg.wait_for_function(f"typeof E!=='undefined' && E.files.length>={n}", timeout=60000)
    ready(pg)
def sections(pg):
    drawer(pg, "stat"); pg.wait_for_selector("#sb-panel-stat details.stat-sec")
    return pg.evaluate("[...document.querySelectorAll('#sb-panel-stat details.stat-sec')].map(d=>d.dataset.s)")

LRD = HERE / "shots" / "kmd_lr_tmp"; LRD.mkdir(parents=True, exist_ok=True)
ds.full_scan(LRD / "S_t0.mzML", 0, np.random.default_rng(1)); ds.full_scan(LRD / "S_t30.mzML", 30, np.random.default_rng(2))
HRD = HERE / "shots" / "kmd_hr_tmp"; HRD.mkdir(parents=True, exist_ok=True)
from dati_pfas import NAMES, PFCA, CSV, write_set        # the same data as the pictures of the manual (tools/dati_pfas.py)
write_set(HRD)
r, r2 = Run(port=8947, wd="/tmp/wdkmd"), Run(port=8948, wd="/tmp/wdkmd2")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        load(pg, [LRD / "S_t0.mzML", LRD / "S_t30.mzML"], 2)
        def lr_off():
            assert not pg.evaluate("BANCO.on()"); assert "kmd" not in sections(pg) and "pfas" not in sections(pg), sections(pg)
        step("LR: the section does not exist", lr_off)
    with sync_playwright() as p:
        pg = r2.page(p)
        load(pg, [HRD / f"{n}.mzML" for n in NAMES], len(NAMES))
        def lazy_search_pin():
            pg.set_viewport_size({"width": 1280, "height": 800})
            pg.evaluate("t => TABELLA.fromText(t)", CSV)
            pg.wait_for_function("TABELLA.table && TABELLA.table.features.length === 9 && !window.KMD", timeout=15000)
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
            pg.fill("#pal-in", "kmd CF2 412.9664")
            pg.wait_for_selector("#pal-l li[role=option]:has-text('Open the KMD panel')", timeout=15000)
            pg.locator("#pal-l li[role=option]:has-text('Open the KMD panel')").first.click()
            pg.wait_for_selector("#kmd-plot #kmd-pin[data-mz='412.9664']", timeout=30000)
            chk = pg.evaluate("""() => {
                const pin = document.querySelector('#kmd-plot #kmd-pin'), c = pin && pin.querySelector('circle[r="12"]');
                return { tab: document.querySelector('#sb-pane')?.dataset.tab, detOpen: !!document.querySelector('#sb-panel-stat details.stat-sec[data-s=kmd]')?.open,
                    unit: document.querySelector('#kmd-unit')?.value, aria: pin?.getAttribute('aria-label') || '', note: document.querySelector('#kmd-pin-note')?.textContent || '',
                    cx: +(c?.getAttribute('cx') || -1), cy: +(c?.getAttribute('cy') || -1), overflow: document.documentElement.scrollWidth > window.innerWidth };
            }""")
            assert chk["tab"] == "stat" and chk["detOpen"] and chk["unit"] == "CF2", chk
            assert "412.9664" in chk["aria"] and "CF2" in chk["aria"] and "412.9664" in chk["note"], chk
            assert 52 <= chk["cx"] <= 310 and 10 <= chk["cy"] <= 216 and not chk["overflow"], chk
            pg.click("#kmd-pin-clear"); pg.wait_for_function("!document.querySelector('#kmd-pin') && !document.querySelector('#kmd-pin-note')", timeout=10000)
        step("searching «kmd CF2 412.9664» before loading KMD opens Statistics on CF2 and marks the typed point", lazy_search_pin)
        def series():
            assert pg.evaluate("BANCO.on()") and "kmd" in sections(pg) and "pfas" in sections(pg), sections(pg)
            pg.evaluate("t => TABELLA.fromText(t)", CSV); pg.wait_for_selector("#kmd-series tbody tr", timeout=30000)
            assert pg.locator("#kmd-series tbody tr").count() == 1, "one candidate series"
            res = pg.evaluate("KMD.result"); s = res["series"][0]
            assert s["members"] == list(range(7)) and s["steps"] == [1] * 6 and s["rho"] > 0.99 and s["spanMDa"] < 1, s
            assert [x["series"] for x in res["rows"][7:]] == [None, None], "unrelated ions stay out"
            assert pg.locator("#kmd-plot g[data-i]").count() == 9 and "7" in pg.inner_text("#kmd-series")
            assert pg.get_attribute("#kmd-plot", "role") == "img" and "CF2" in pg.get_attribute("#kmd-plot", "aria-label")
        step("a CF2 series: one candidate with members, steps and a retention trend; unrelated ions stay out", series)
        def series_focus():
            row = pg.locator("#kmd-series tbody tr")
            row.focus()
            for key, count in [("Enter", 7), ("Space", 9)]:
                pg.keyboard.press(key)
                assert pg.locator("#kmd-tab tbody tr").count() == count, key
                assert row.evaluate("el => el === document.activeElement"), key
        step("Enter filters a series and Space clears it without losing keyboard focus", series_focus)
        def click():
            pg.locator("#kmd-plot g[data-i]").nth(2).dispatch_event("click"); pg.wait_for_function("E.panels.some(p => p.kmdIon)", timeout=30000)
            assert pg.evaluate("KMD.result") is not None and pg.locator("#kmd-tab tr.sel").count() == 1
        step("a click on a point opens the XIC of the ion", click)
        def table():
            pg.evaluate("TDATI.open && 1"); t = pg.evaluate("KMD.plotTable()"); assert len(t["rows"]) == 9 and t["head"][4] == "KMD", t["head"]
        step("the plot has its data table", table)
        def pfas():
            pg.evaluate("document.querySelector('#sb-panel-stat details.stat-sec[data-s=pfas]').open = true")
            pg.click("#pfas-go"); pg.wait_for_function("PFAS.result && PFAS.result.rows.length === 9", timeout=120000)
            rows = pg.evaluate("PFAS.result.rows.map(r => ({mz: r.mz, f: r.formula, c: r.c, mdc: r.mdc, ev: r.ms2 ? r.ms2.ev.n : null, fr: r.ms2 ? r.ms2.ev.frags.map(x => x.label) : []}))")
            assert [r["f"] for r in rows[:7]] == [f"C{n}F{2 * n - 1}O2" for n in range(4, 11)], [r["f"] for r in rows]
            assert rows[4]["c"] == 8 and abs(rows[4]["mdc"] - (PFCA[4] - round(PFCA[4])) / 8) < 1e-9
            assert rows[7]["f"] is None and rows[8]["f"] is None, "no fluorinated formula for unrelated ions"
            assert rows[4]["ev"] >= 5 and rows[4]["fr"] == ["CF3", "C2F5", "C3F7", "C4F9"], rows[4]
            assert 1 <= rows[2]["ev"] < rows[4]["ev"], rows[2]
            assert rows[7]["ev"] == 0 and rows[0]["ev"] is None, "unrelated ion: no evidence; ion never selected: no MS2"
            assert pg.locator("#pfas-plot g[data-i]").count() == 7 and pg.get_attribute("#pfas-plot", "role") == "img"
            assert pg.locator("#pfas-ev tbody tr").count() == 3 and "CF3" in pg.inner_text("#pfas-ev")
            t = pg.evaluate("PFAS.plotTable()"); assert len(t["rows"]) == 7 and t["head"][4] == "m/C", t["head"]
        step("PFAS: candidate formula, MD/C and m/C, fragments and losses of the MS2 as evidence; unrelated ions have none", pfas)
        def pfas_click():
            pg.locator("#pfas-plot g[data-i]").nth(4).dispatch_event("click")
            pg.wait_for_function("E.panels.some(p => p.pfasIon) && E.panels.some(p => p.pfasMs2)", timeout=30000)
            assert pg.locator("#pfas-tab tr.sel").count() == 1
        step("PFAS: a click opens the XIC and the MS2 scan", pfas_click)
        def pfas_capped():
            assert pg.evaluate("PFAS.result.total") == 9 and pg.locator("#pfas-capped").count() == 0, "every ion examined: no note"
            pg.evaluate("PFAS.result.total = 400")          # a table longer than the view's cap: the summary says so once, with the next step
            pg.locator("#pfas-plot g[data-i]").nth(4).dispatch_event("click"); pg.wait_for_selector("#pfas-capped", timeout=10000)
            want = pg.evaluate("I18N.t('pfas.capped', { n: 9, m: 400, go: I18N.t('kmd.go') })")
            assert pg.inner_text("#pfas-capped") == want and pg.locator("#pfas-res .err").count() == 0, pg.inner_text("#pfas-capped")
        step("PFAS: a table longer than the cap of the view gets one calm note with the next step", pfas_capped)
        def pfas_long():
            light = "".join(f"\n{100 + i},{100 + i * 0.01:.4f},1.0,1,1" for i in range(4998))      # 4998 light, tiny ions before the nine: seven rows over the limit of the engine
            head, rest = CSV.split("\n", 1)
            pg.evaluate("t => TABELLA.fromText(t)", head + light + "\n" + rest); pg.wait_for_function("TABELLA.table && TABELLA.table.features.length === 5007", timeout=15000)
            pg.evaluate("document.querySelector('#sb-panel-stat details.stat-sec[data-s=pfas]').open = true")
            pg.click("#pfas-go"); pg.wait_for_function("PFAS.result && PFAS.result.total === 5007", timeout=120000)
            got = pg.evaluate("PFAS.result.rows.filter(r => TABELLA.table.features[r.i].mz !== r.mz).length"); assert got == 0, f"{got} rows point at another ion of the table"
            last = pg.evaluate("PFAS.result.rows.slice(-9).map(r => r.formula)"); assert last[:7].count(None) == 0 and "C8F15O2" in last, last
            assert pg.evaluate("PFAS.result.rows.length") == 5000 and pg.locator("#pfas-capped").count() == 1, "the largest ions, with the note"
            pg.evaluate("t => TABELLA.fromText(t)", CSV); pg.wait_for_function("TABELLA.table.features.length === 9", timeout=15000)
        step("PFAS: a table over the limit keeps its largest ions, each at its own place in the table", pfas_long)
        def unit():
            pg.select_option("#kmd-unit", "CH2"); pg.click("#kmd-go"); pg.wait_for_function("KMD.params.unit==='CH2' && KMD.result && KMD.result.unit.id==='CH2'", timeout=10000)      # the result follows the parameter
            assert pg.evaluate("KMD.result.series.length") == 0 or pg.evaluate("KMD.result.series[0].members.length") < 7, "another unit does not regroup the CF2 series"
            pg.reload(); pg.wait_for_timeout(1500); assert pg.evaluate("KMD.params.unit") == "CH2", "the parameters come back"
        step("another unit regroups, the parameters are saved", unit)
        def any_formula():
            peg = "\n".join(f"{20 + i},{217.1046 + 44.026215 * k:.4f},{3 + 0.5 * k:.2f},1,1" for i, k in enumerate([0, 1, 2, 4, 5]))
            ready(pg); pg.evaluate("t => TABELLA.fromText(t)", CSV.rstrip() + "\n" + peg); pg.wait_for_function("TABELLA.table.features.length === 14", timeout=15000)
            pg.evaluate("document.querySelector('#sb-panel-stat details.stat-sec[data-s=kmd]').open = true"); pg.select_option("#kmd-unit", label="Other formula")
            assert pg.evaluate("document.activeElement.id") == "kmd-formula"
            pg.fill("#kmd-formula", "PEG"); pg.click("#kmd-go"); pg.wait_for_function("document.querySelector('#kmd-msg').textContent.includes('PEG')", timeout=10000)
            assert pg.get_attribute("#kmd-formula", "aria-invalid") == "true" and pg.evaluate("KMD.result") is None and pg.locator("#kmd-plot").count() == 0, "an unreadable unit never falls back to CF2"
            pg.fill("#kmd-formula", "C2H4O"); pg.click("#kmd-go"); pg.wait_for_function("KMD.result && KMD.result.unit.id === 'C2H4O'", timeout=10000)
            s = pg.evaluate("KMD.result.series"); assert [x["steps"] for x in s] == [[1, 1, 2, 1]], s
            assert pg.inner_text("#kmd-msg") == "" and pg.get_attribute("#kmd-formula", "aria-invalid") is None
        step("any formula is a unit, a missing member shows in the steps, a text that is no formula is said", any_formula)
        def all_units():
            pg.select_option("#kmd-unit", "all"); pg.click("#kmd-go"); pg.wait_for_selector("#kmd-units tbody tr", timeout=10000)
            assert pg.evaluate("[...document.querySelectorAll('#kmd-units tbody tr')].map(r => r.dataset.unit)") == ["CF2", "C2H4O"], pg.inner_text("#kmd-units")
            pg.locator("#kmd-units tbody tr").nth(1).focus(); pg.keyboard.press("Enter"); pg.wait_for_selector("#kmd-series tr.sel", timeout=10000)
            assert pg.evaluate("KMD.params.unit") == "C2H4O" and pg.locator("#kmd-tab tbody tr").count() == 5
            pg.select_option("#kmd-z", "2"); pg.click("#kmd-go"); pg.wait_for_function("KMD.result && KMD.result.charge === 2", timeout=10000)
            pg.select_option("#kmd-z", "1"); pg.click("#kmd-go"); pg.wait_for_function("KMD.result && !KMD.result.charge", timeout=10000)
        step("every unit of the list in one table, a row opens its series; the charge reaches the engine", all_units)
        def out_of_range_and_responsive_pin():
            ready(pg)
            pg.evaluate("t => TABELLA.fromText(t)", CSV)
            pg.evaluate("() => { const d = document.querySelector('#sb-panel-stat details.stat-sec[data-s=kmd]'); if (d) d.open = false; }")
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
            pg.fill("#pal-in", "kmd CF2 712.9472")
            pg.wait_for_selector("#pal-l li[role=option]:has-text('Open the KMD panel')", timeout=15000)
            pg.locator("#pal-l li[role=option]:has-text('Open the KMD panel')").first.click()
            pg.wait_for_selector("#kmd-plot #kmd-pin[data-mz='712.9472']", timeout=30000)
            pg.locator("#kmd-pin").focus()
            chk = pg.evaluate("""() => {
                const pin = document.querySelector('#kmd-plot #kmd-pin'), c = pin && pin.querySelector('circle[r="12"]');
                return { unit: KMD.result && KMD.result.unit.id, detOpen: !!document.querySelector('#sb-panel-stat details.stat-sec[data-s=kmd]')?.open,
                    focused: document.activeElement && document.activeElement.id === 'kmd-pin', cx: +(c?.getAttribute('cx') || -1), cy: +(c?.getAttribute('cy') || -1) };
            }""")
            assert chk["unit"] == "CF2" and chk["detOpen"] and chk["focused"] and 52 <= chk["cx"] <= 310 and 10 <= chk["cy"] <= 216, chk
            # Playwright Chromium viewport emulation (not physical devices): desktop 1440/1280 and tablet landscape/portrait
            for w, h_vp in [(1440, 900), (1280, 800), (1024, 768), (768, 1024)]:
                pg.set_viewport_size({"width": w, "height": h_vp})
                wait_for_js(pg, f"window.innerWidth === {w}")
                if w < 1100:
                    pg.evaluate("if (!document.querySelector('#v-data.sb-open')) document.querySelector('#sb-toggle')?.click()")
                wait_for_js(pg, "document.querySelector('#v-data.sb-open') && document.querySelector('#kmd-pin') && document.querySelector('#kmd-pin').getBoundingClientRect().width > 0")
                ov = pg.evaluate("() => ({ sw: document.documentElement.scrollWidth, iw: window.innerWidth })")
                assert ov["sw"] <= ov["iw"], (w, h_vp, ov)
            pg.set_viewport_size({"width": 1280, "height": 800})
        step("unit switch recomputes, out-of-range point stays inside expanded axes, focusable, zero overflow across desktop and emulated tablet", out_of_range_and_responsive_pin)
finally:
    r.close(); r2.close()
r.report(); r2.report()
for s in steps: print(" ", s)
