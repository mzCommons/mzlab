"""What the open files cannot do stays in its place, grey, with the reason as its tooltip (NEEDS of azioni.js): the «+» buttons of the work-area bar,
the Scan menu of the header bar (Precursor tree, Fragmentation graph), Search, the XIC and the DDA tools of the panel bar, the gradient and pressure of the right-click menu. Synthetic files only."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load, hr_variants
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_needs.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
SHOTS = os.environ.get("MZLAB_SHOTS_DIR")
# a button: shown, aria-disabled, its tooltip
BTN = "(q => { const b = document.querySelector(q); return { shown: !!b && !b.hidden && !!b.offsetParent, off: b && b.getAttribute('aria-disabled'), tip: b && b.title }; })"

def mrm_only():
    r = Run(port=8731, wd="/tmp/wd_needs_mrm")
    try:
        with sync_playwright() as p:
            pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 900})
            pg.set_input_files("#pick", [mz("B_MRM-t0")])
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=1", timeout=30000)
            pg.click("text=Load data"); ready(pg)
            def add_buttons():
                b = pg.evaluate(BTN + "('#np-mrm')"); assert b["shown"] and b["off"] == "false", b
                n = pg.evaluate("E.panels.length")
                pg.focus("#np-mrm")
                enabled = pg.eval_on_selector("#np-mrm", "b => getComputedStyle(b).color")
                for q, why in (("#np-chrom", "The open files have no scans"), ("#np-spec", "The open files have no scans"), ("#np-map", "No full-scan file open")):
                    b = pg.evaluate(BTN + f"('{q}')"); assert b == {"shown": True, "off": "true", "tip": why}, (q, b)
                    pg.keyboard.press("Tab")
                    assert pg.locator(q + ":focus").count(), q
                    assert pg.eval_on_selector(q, "b => getComputedStyle(b).color") != enabled, q
                pg.keyboard.press("Enter"); frames(pg, 3)
                assert pg.evaluate("E.panels.length") == n, "a grey button ignores Enter"
                pg.click("#np-map", force=True); frames(pg, 4)
                assert pg.evaluate("E.panels.length") == n and not pg.evaluate("E.panels.some(q => q.type === 'map')"), "a grey button does nothing"
                if SHOTS: pg.locator("#tools").screenshot(path=f"{SHOTS}/needs-mrm-bar.png")
            step("MRM file: + Map, + Chromatogram, + Spectrum stay, grey and focusable with the reason; Enter and click do nothing", add_buttons)
            def search():
                open_search(pg); pg.fill("#pal-in", "map")
                # The first search can still be loading the command matcher.
                row = pg.locator("#pal-l li[role=option]", has_text="Add RT-m/z map").first
                assert row.get_attribute("aria-disabled") == "true" and row.get_attribute("title") == "No full-scan file open"
                assert "No full-scan file open" in row.inner_text()
                row.click(force=True); frames(pg, 3)
                assert not pg.evaluate("E.panels.some(q => q.type === 'map')"), "Search runs nothing for a grey row"
                if SHOTS: pg.locator("#paletta .pal-b").screenshot(path=f"{SHOTS}/needs-search.png")
                for q, name in (("pressure", "Show pressure on chromatogram"), ("gradient", "Show gradient (%B) on chromatogram")):
                    pg.fill("#pal-in", q)
                    off = pg.locator("#pal-l li[role=option]", has_text=name).first.get_attribute("aria-disabled")
                    has = pg.evaluate("!!lineHere(p => GRADIENTE.%s(p))" % ("pressHave" if q == "pressure" else "have"))
                    assert (off == "true") != has, (q, off, has)      # grey exactly when no trace of the file has it
                pg.keyboard.press("Escape")
            step("Search: the map row is grey with the reason and runs nothing; pressure and gradient grey when no trace has them", search)
            def overlays():
                b = pg.locator(".pnl.mrm canvas").first.bounding_box(); pg.mouse.click(b["x"] + b["width"] * .5, b["y"] + b["height"] * .5, button="right")
                wait_for_js(pg, "!document.getElementById('ctx').hidden")
                pg.evaluate("(() => { const m = document.querySelector('#ctx [data-azione=\"menu.more\"]'); if (m) m.click(); })()"); frames(pg, 2)      # a full menu: grey rows go first under «More»
                rows = pg.evaluate("[...document.querySelectorAll('#ctx [data-azione]')].map(d => [d.dataset.azione, d.classList.contains('dim'), d.title])")
                has = pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'mrm'); return { 'chrom.grad': GRADIENTE.have(p), 'chrom.press': GRADIENTE.pressHave(p) }; })()")
                why = {"chrom.grad": "No gradient for the files of this chart", "chrom.press": "No pressure trace for the files of this chart"}
                for a in why:
                    row = next((r for r in rows if r[0] == a), None)
                    assert row, (a, rows)                                         # always in the menu of a chromatogram
                    assert row[1] == (not has[a]) and (has[a] or row[2] == why[a]), (a, row, has)      # grey with the reason exactly when this chart's files lack it
                    if not has[a]:
                        pg.evaluate(f"document.querySelector(\"#ctx [data-azione='{a}']\").click()"); frames(pg, 3)
                        assert not pg.evaluate("E.panels.some(q => q.overlay)"), "a grey entry runs nothing"
                pg.keyboard.press("Escape")
            step("right-click on a chromatogram: «Show gradient» and «Show pressure» stay, grey with the reason when its files have none", overlays)
            def libraries():
                open_search(pg); pg.fill("#pal-in", "library")
                pg.locator("#pal-l li[role=option]", has_text="Spectrum search with the libraries").first.wait_for()
                rows = pg.evaluate("[...document.querySelectorAll('#pal-l li[role=option]')].map(l => [l.querySelector('.pal-t').innerText, l.getAttribute('aria-disabled'), l.title])")
                got = {n: [d, t] for n, d, t in rows}
                assert got.get("Spectral libraries") == [None, ""], rows       # found and usable with low-resolution data
                assert got.get("Spectrum search with the libraries") == ["true", "Only with high-resolution or GC-MS (EI) files"], rows      # found, grey with the reason
                if SHOTS: pg.locator("#paletta .pal-b").screenshot(path=f"{SHOTS}/needs-search-library.png")
                search_run(pg, "Spectral libraries")
                wait_for_js(pg, "!!document.getElementById('lib-fchoose') && !document.getElementById('lib-fchoose').hidden", 15000)
                pg.keyboard.press("Escape")
            step("Search «library» with low-resolution data: the libraries open; the high-resolution identification is grey with the reason", libraries)
        r.close()
    except Exception as e:
        steps.append(("run (MRM)", "FAIL " + str(e)[:300]))
        try: r.close()
        except Exception: pass

def hr_ms1():
    d = synth("needs"); full = hr_variants(next(d.glob("*Exploris*.mzML")), d)[0]
    r = Run(port=8732, wd="/tmp/wd_needs_hr")
    try:
        with sync_playwright() as p:
            pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 900})
            load(pg, [full], n=1); ready(pg); frames(pg, 6)
            def scan_menu():
                pg.click("#stbar [data-cmd-car=scan]"); pg.wait_for_selector("#stmenu")
                items = pg.evaluate("[...document.querySelectorAll('#stmenu [role^=menuitem]')].map(b => [b.innerText.trim(), b.getAttribute('aria-disabled'), b.title])")
                assert [i[0] for i in items] == ["Header of the scan", "List of the scans", "Precursor tree", "Fragmentation graph"], items
                assert items[2][1:] == ["true", "This file has no MS2 or MSn scans"] and items[3][1:] == ["true", "Only with one MSn infusion file open alone"], items
                assert items[0][1] is None and items[1][1] is None, items
                if SHOTS: pg.locator("#stmenu").screenshot(path=f"{SHOTS}/needs-scan-menu.png")
                tab = pg.evaluate("BARRA.curTab"); pg.click("#stmenu [role^=menuitem] >> nth=2", force=True); frames(pg, 3)
                assert pg.evaluate("BARRA.curTab") == tab and pg.is_visible("#stmenu"), "a grey entry neither runs nor closes the menu"
                pg.keyboard.press("End")
                assert pg.locator('#stmenu [aria-disabled=true]:focus').inner_text().strip() == "Fragmentation graph"
                pg.keyboard.press("Enter")
                assert pg.evaluate("BARRA.curTab") == tab and pg.is_visible("#stmenu")
                pg.keyboard.press("Escape")
                assert pg.locator('#stbar [data-cmd-car=scan][aria-expanded=false]:focus').count()
            step("HR file without MS2: Precursor tree and Fragmentation graph are grey with the reason", scan_menu)
            def mrm_button():
                b = pg.evaluate(BTN + "('#np-mrm')"); assert b["off"] == "true" and b["tip"] == "No MRM or SIM file open", b
                b = pg.evaluate(BTN + "('#np-map')"); assert b["off"] == "false" and b["tip"] != "No full-scan file open", b
            step("HR file: + MRM is off with the reason, + Map is a plain button", mrm_button)
            def dda_tools():
                bar = "[...document.querySelectorAll('#pbar [data-a]')].filter(b => !b.hidden).map(b => [b.dataset.a, b.getAttribute('aria-disabled'), b.title || b.dataset.tip || ''])"
                pg.evaluate("setActive(E.panels.find(q => q.type === 'spec'))"); frames(pg, 4)
                got = {a: [d, t] for a, d, t in pg.evaluate(bar)}
                hd = pg.evaluate("(()=>{const b=E.panels.find(q => q.type === 'spec').el.querySelector('.hd [data-a=ms2mk]');return b&&!b.hidden?[b.getAttribute('aria-disabled'), b.title || b.dataset.tip || '']:null})()")      # the flags switch lives in the spectrum header
                assert got.get("ddaw") == ["true", "This file has no MS2 scans"] and hd == ["true", "This file has no MS2 scans"], (got, hd)
                if SHOTS: pg.locator("#pbar").screenshot(path=f"{SHOTS}/needs-pbar-spec.png")
                n = pg.evaluate("E.panels.length"); pg.click("#pbar [data-a=ddaw]", force=True); frames(pg, 3)
                assert not pg.evaluate("!!document.querySelector('.dw-pop')") and pg.evaluate("E.panels.length") == n, "a grey DDA button opens nothing"
                assert pg.evaluate("AZIONI.why(AZIONI.get('spec.ms2'), {view: 'spec', p: E.panels.find(q => q.type === 'spec')})") == "This file has no MS2 scans"
                pg.evaluate("setActive(E.panels.find(q => q.type === 'chrom'))"); frames(pg, 4)
                got = {a: [d, t] for a, d, t in pg.evaluate(bar)}
                assert got.get("ms2tri") == ["true", "This file has no MS2 scans"], got
            step("HR file without MS2: the DDA tools of the panel bar and «MS2 of the peak» are grey with the reason", dda_tools)
        r.close()
    except Exception as e:
        steps.append(("run (HR)", "FAIL " + str(e)[:300]))
        try: r.close()
        except Exception: pass

mrm_only()
hr_ms1()
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
