"""Header toolbar and drawer of the Data view (LR and HR): one place per tool, drawer closed/overlaid/pinned, Esc and focus,
side by drag and by keyboard, remembered state, HR menu by keyboard, no button wrapped or cut at 1280/1440/1680 and on iPad."""
# covers: mzlab/web/paletta.js, mzlab/web/barra.js, mzlab/web/toolbar-groups.js, mzlab/web/features.js, mzlab/web/stat.js
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_strumenti.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))

EX = ROOT / "mzlab" / "web" / "esempi" / "FullScan-15min.mzML"
D = synth("strumenti")
r = Run(port=8957, wd="/tmp/wd_strumenti")

# a toolbar that fits: one row, every visible button inside the bar, no text cut
FIT = """(() => {
  const h = document.querySelector('header'), bar = document.querySelector('#stbar'), br = bar.getBoundingClientRect();
  const tops = [...h.children].filter(e => e.offsetParent && e.getBoundingClientRect().height).map(e => Math.round(e.getBoundingClientRect().top + e.getBoundingClientRect().height / 2));
  const btns = [...bar.querySelectorAll('.tb')].filter(b => !b.hidden && b.offsetParent);
  return {rows: Math.max(...tops) - Math.min(...tops), hh: h.getBoundingClientRect().height, clipped: btns.filter(b => { const q = b.getBoundingClientRect(); return q.right > br.right + 1 || q.left < br.left - 1; }).map(b => b.dataset.cmd || b.dataset.cmdMain || b.dataset.cmdCar),
    cut: btns.filter(b => [...b.querySelectorAll('.tl')].some(l => l.offsetParent && l.scrollWidth > l.clientWidth + 1)).map(b => b.dataset.cmd), n: btns.length, lab: bar.classList.contains('lab-all'), lvl: bar.classList.contains('lab-all') ? 'all' : bar.classList.contains('lab-main') ? 'main' : 'none', dropped: (document.querySelector('#stbar').dataset.dropped || ''), wrapped: btns.filter(b => b.getBoundingClientRect().height > 48).length};
})()"""

try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1500, "height": 1000})
        stage(pg, [EX]); pg.click("text=Load data"); ready(pg)

        # waits on the state the next line checks (never a fixed pause)
        FOLLOW = "E.panels.filter(p=>p.full).every(p=>Math.abs(p.w - Q('#dpanels').clientWidth) <= 2)"
        def shown(sel, p=None): (p or pg).wait_for_selector(sel, state="visible")
        def gone(sel, p=None): (p or pg).wait_for_selector(sel, state="hidden")
        def resize(w, h, p=None):
            """Resize and wait until the bar has measured itself for the new width (BARRA.fit runs once per frame after the resize)."""
            p = p or pg; n0 = p.evaluate("BARRA.fitStats.n"); same = p.viewport_size == {"width": w, "height": h}
            p.set_viewport_size({"width": w, "height": h}); wait_for_js(p, f"window.innerWidth === {w}" + ("" if same else f" && BARRA.fitStats.n > {n0}"))

        def bar():
            assert pg.get_attribute("#stbar", "role") == "toolbar" and pg.get_attribute("#stbar", "aria-label") == "Tools"
            assert pg.locator("#sidebar-tablist").count() == 0, "no rail"
            ids = pg.evaluate("[...document.querySelectorAll('#stbar > button[data-cmd]')].filter(b=>!b.hidden).map(b=>b.dataset.cmd)")
            assert ids == ["file", "libraries", "addloss", "qaqc", "ptable", "search"], ids
            lab = pg.evaluate("[...document.querySelectorAll('#stbar > button[data-cmd]')].filter(b=>!b.hidden).map(b=>b.innerText.trim())")
            assert lab == ["Files", "Libraries", "Adducts & losses", "QA/QC", "Periodic table", "Search"], lab
            for b in pg.query_selector_all("#stbar > button[data-cmd]"):
                if b.is_visible(): assert b.get_attribute("aria-label") and (b.get_attribute("title") or b.get_attribute("data-tip")) and b.query_selector("svg"), b.get_attribute("data-cmd")
            assert pg.evaluate("document.querySelectorAll('header button#np-pc, header button#np-bt').length") == 0, "PubChem and BioTransformer are no bar buttons"
            assert pg.is_visible("#dfiles") and pg.evaluate("BARRA.curTab") == "file", "first start on a wide screen: the File panel is open"
        step("barra in the header (role toolbar), Files/Libraries/adducts & losses (with the calculator)/lists/table in this order, words under the icons, no rail, File panel open at first start", bar)

        def other_menu():
            assert not pg.is_visible("#stbar [data-cmd=more]"), "no overflow at full width"
            t = open_search(pg); assert "not in the bar" not in t.lower() and "PubChem" not in t and "BioTransformer" not in t and "Enter runs" not in t, t
            assert "tool" in (pg.get_attribute("#tb-search", "title") or pg.get_attribute("#tb-search", "data-tip") or "")      # the tooltip says the search finds tools too (cmd.search.tip)
            pg.keyboard.press("Escape"); assert not pg.is_visible("#paletta") and pg.evaluate("document.activeElement.id") == "tb-search"
        step("empty Search has no «Not in the bar» section, no PubChem/BioTransformer and no key hint; Esc closes and gives the focus back", other_menu)

        def open_close():
            close_side(pg); gone("#dfiles"); wait_for_js(pg, FOLLOW)      # open at first start: close it, then reopen with the tool button
            w0 = pg.evaluate("E.panels[0].w")
            pg.click("#stbar [data-cmd=file]"); shown("#dfiles"); shown("#flst"); wait_for_js(pg, f"E.panels[0].w < {w0} - 150 && document.querySelector('#dfiles').contains(document.activeElement)")
            assert pg.is_visible("#dfiles") and pg.is_visible("#flst"), "file list in the panel"
            assert pg.get_attribute("#stbar [data-cmd=file]", "aria-pressed") == "true" and "on" in pg.get_attribute("#stbar [data-cmd=file]", "class")
            assert pg.evaluate("E.panels[0].w") < w0 - 150, "the panel is docked: the charts narrow"
            assert pg.evaluate("document.querySelector('#dfiles').contains(document.activeElement)"), "focus moves into the panel"
            pg.keyboard.press("Escape"); frames(pg, 6); assert pg.is_visible("#dfiles"), "docked: Esc does not close it"       # nothing should happen: a few frames are the whole wait
            pg.mouse.click(900, 500); frames(pg, 6); assert pg.is_visible("#dfiles"), "docked: a click on the charts does not close it"
            pg.click("#stbar [data-cmd=file]"); gone("#dfiles"); wait_for_js(pg, f"E.panels[0].w === {w0} && document.activeElement.dataset.cmd === 'file'")
            assert not pg.is_visible("#dfiles") and pg.get_attribute("#stbar [data-cmd=file]", "aria-pressed") == "false", "the same button hides it"
            assert pg.evaluate("document.activeElement.dataset.cmd") == "file", "the focus goes back to the button"
            assert pg.evaluate("E.panels[0].w") == w0, "the charts get the page back"
            pg.click("#stbar [data-cmd=file]"); shown("#dfiles"); close_side(pg); gone("#dfiles"); assert not pg.is_visible("#dfiles")
        step("panel: docks next to the charts (they narrow), the same button / × hide it, focus in and back", open_close)

        def change():
            pg.click("#stbar [data-cmd=addloss]"); shown("#calcdlg"); wait_for_js(pg, "document.querySelector('#sb-title').innerText === 'Adducts & losses' && document.querySelector('#stbar [data-cmd=addloss]').getAttribute('aria-pressed') === 'true'")
            assert pg.is_visible("#calcdlg") and pg.is_visible("#calcin"), "one page: the calculator on top of the lists"
            pg.click("#al-calc-tg"); gone("#calcdlg"); assert pg.get_attribute("#al-calc-tg", "aria-expanded") == "false" and pg.evaluate("!BARRA.isOpen('calc')")
            pg.click("#al-calc-tg"); shown("#calcdlg"); assert pg.evaluate("BARRA.isOpen('calc')")
            pg.click("#stbar [data-cmd=addloss]"); gone("#sb-panel-losses"); assert pg.get_attribute("#stbar [data-cmd=addloss]", "aria-pressed") == "false", "a second click on the same tool goes back to the previous one"
            click_lists(pg); shown("#sb-panel-lists"); assert pg.is_visible("#sb-panel-lists")
            pg.click("#stbar [data-cmd=ptable]"); wait_for_js(pg, "document.querySelector('#refdlg').open"); assert pg.evaluate("document.querySelector('#refdlg').open"), "the table stays a window"
            pg.evaluate("document.querySelector('#refdlg').close()")
            close_side(pg); gone("#dfiles"); assert not pg.is_visible("#dfiles")
        step("one tool at a time in the drawer; the periodic table stays the window #refdlg", change)

        def larghezza():
            pg.click("#stbar [data-cmd=file]"); shown("#dfiles")
            h = pg.locator("#sidebar-resize-handle")
            assert h.get_attribute("role") == "separator" and h.get_attribute("aria-orientation") == "vertical" and h.get_attribute("tabindex") == "0"
            pg.evaluate("BARRA.setWidth(300)"); w300 = pg.evaluate("Q('#dpanels').clientWidth")
            h.focus(); pg.keyboard.press("ArrowRight"); wait_for_js(pg, f"BARRA.width === 316 && Q('#dpanels').clientWidth < {w300}")
            assert pg.evaluate("BARRA.width") == 316 and pg.evaluate("Q('#dpanels').clientWidth") < w300, "left panel: → widens it, the charts narrow"
            pg.keyboard.press("Home"); wait_for_js(pg, "BARRA.width === 280"); assert pg.evaluate("BARRA.width") == 280
            pg.keyboard.press("End"); wait_for_js(pg, "BARRA.width === 560"); assert pg.evaluate("BARRA.width") == 560
            pg.keyboard.press("Enter"); wait_for_js(pg, "BARRA.width >= 280 && BARRA.width <= 300"); assert 280 <= pg.evaluate("BARRA.width") <= 300
            pg.evaluate("BARRA.setWidth(1000)"); assert pg.evaluate("BARRA.width") == 560, "never wider than 560 px"
            wait_for_js(pg, FOLLOW)
            assert pg.evaluate("E.panels.filter(p=>p.full).every(p=>Math.abs(p.w - Q('#dpanels').clientWidth) <= 2)"), "the charts follow the narrower page"
            h.dblclick(); wait_for_js(pg, "BARRA.width >= 280 && BARRA.width <= 300"); assert 280 <= pg.evaluate("BARRA.width") <= 300, "double click = the automatic width"
            close_side(pg); gone("#dfiles")
        step("splitter (role separator): keyboard, Home/End, double click, 280-560 px", larghezza)

        def side():
            assert pg.locator("#sb-side-tog").count() == 0, "the useless «move to the right» button is gone"
            pg.click("#stbar [data-cmd=file]"); shown("#dfiles")
            b = pg.locator("#sb-title").bounding_box(); x0, y0 = b["x"] + 4, b["y"] + b["height"] / 2
            pg.mouse.move(x0, y0); pg.mouse.down(); pg.mouse.move(x0 + 40, y0, steps=3)
            assert pg.is_visible(".sb-dz.l") and pg.is_visible(".sb-dz.r") and pg.is_visible(".sb-ghost"), "two strips and a small ghost while dragging"
            assert pg.locator(".sb-dz-prev").count() == 0, "no full-size overlay"
            pw = pg.evaluate("Math.round(document.querySelector('#dfiles').getBoundingClientRect().width)")
            for sel in (".sb-dz.l", ".sb-dz.r"):
                assert abs(pg.evaluate(f"document.querySelector('{sel}').getBoundingClientRect().width") - pw) <= 2, "strip = the panel's real width"
            assert pg.locator(".sb-dz.hot").count() == 1, "exactly one highlighted target"
            pg.mouse.move(1300, 300, steps=6); wait_for_js(pg, "document.querySelector('.sb-dz.r').classList.contains('hot')")
            assert "hot" in pg.get_attribute(".sb-dz.r", "class") and "hot" not in pg.get_attribute(".sb-dz.l", "class") and pg.locator(".sb-dz.hot").count() == 1
            wait_for_js(pg, "document.body.dataset.sbShift === 'l'")
            wait_for_js(pg, "document.querySelector('#v-workspace').getBoundingClientRect().right <= document.querySelector('.sb-dz.r').getBoundingClientRect().left + 1")
            assert pg.evaluate("document.querySelector('#v-workspace').getBoundingClientRect().right <= document.querySelector('.sb-dz.r').getBoundingClientRect().left + 1"), "the plots are not covered by the target strip"
            pg.mouse.move(750, 300, steps=4); wait_for_js(pg, "document.querySelectorAll('.sb-dz.hot').length === 0")
            assert pg.locator(".sb-ghost.no").count() == 0 and "Release outside" not in pg.inner_text("body"), "no red cancel tag outside the strips"
            assert pg.evaluate("document.body.dataset.sbShift") == "", "outside the strips: preview back, nothing to drop"
            pg.mouse.up(); wait_for_js(pg, "document.querySelectorAll('.sb-dz').length === 0")
            assert pg.evaluate("BARRA.side") == "left" and pg.locator(".sb-dz").count() == 0, "release outside the strips cancels"
            pg.mouse.move(x0, y0); pg.mouse.down(); pg.mouse.move(x0 + 40, y0, steps=3); pg.mouse.move(1300, 300, steps=4)
            pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelectorAll('.sb-dz').length === 0"); pg.mouse.up()
            assert pg.evaluate("BARRA.side") == "left" and pg.locator(".sb-dz").count() == 0, "Esc cancels the drag"
            pg.mouse.move(x0, y0); pg.mouse.down(); pg.mouse.move(x0 + 40, y0, steps=3)
            pg.mouse.move(1300, 300, steps=6); wait_for_js(pg, "document.querySelector('.sb-dz.r').classList.contains('hot')")
            pg.mouse.up(); wait_for_js(pg, "BARRA.side === 'right' && document.querySelector('#dfiles').getBoundingClientRect().right > 1480")
            assert pg.evaluate("BARRA.side") == "right" and pg.evaluate("document.querySelector('#dfiles').getBoundingClientRect().right") > 1480, pg.evaluate("BARRA.side")
            assert pg.locator(".sb-dz").count() == 0
            assert pg.evaluate("localStorage.getItem('mzlab.bar.side')") == "right"
            pg.keyboard.press("Alt+Shift+ArrowLeft"); wait_for_js(pg, "BARRA.side === 'left' && document.querySelector('#dfiles').getBoundingClientRect().left < 20")
            assert pg.evaluate("BARRA.side") == "left" and pg.evaluate("document.querySelector('#dfiles').getBoundingClientRect().left") < 20
            pg.keyboard.press("Alt+Shift+ArrowRight"); wait_for_js(pg, "BARRA.side === 'right'"); assert pg.evaluate("BARRA.side") == "right"
            w_dp = pg.evaluate("Q('#dpanels').getBoundingClientRect().left")
            b = pg.locator("#sb-title").bounding_box(); x0, y0 = b["x"] + 4, b["y"] + b["height"] / 2
            pg.mouse.move(x0, y0); pg.mouse.down(); pg.mouse.move(100, 300, steps=6); pg.mouse.up(); wait_for_js(pg, f"BARRA.side === 'left' && Q('#dpanels').getBoundingClientRect().left > {w_dp} + 150 && " + FOLLOW)
            assert pg.evaluate("BARRA.side") == "left"
            assert pg.evaluate("Q('#dpanels').getBoundingClientRect().left") > w_dp + 150, "the charts move to the free side"
            assert pg.evaluate("E.panels.filter(p=>p.full).every(p=>Math.abs(p.w - Q('#dpanels').clientWidth) <= 2)")
            close_side(pg); gone("#dfiles")
        step("side by drag and drop of the header (drop zones, preview, charts move) and Alt+Shift+arrows; remembered in mzlab.bar.side", side)

        def ricorda():
            pg.click("#stbar [data-cmd=addloss]"); pg.click("#al-t-losses"); wait_for_js(pg, "(BARRA.curTab === 'addloss' && BARRA.curSub === 'losses')")
            pg.evaluate("BARRA.setWidth(320)"); pg.evaluate("BARRA.setSide('right')")
            st = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.bar.lr'))"); assert st["w"] == 320 and st["tab"] == "addloss" and st["sub"] == "losses" and st["open"] and "pinned" not in st, st
            pg.reload(); ready(pg)
            assert pg.is_visible("#dfiles") and pg.evaluate("BARRA.side === 'right' && BARRA.width === 320 && (BARRA.curTab === 'addloss' && BARRA.curSub === 'losses')"), "open, tool, side and width come back"
            assert pg.is_visible("#sb-panel-losses"), "the restored panel is painted"
            close_side(pg); pg.evaluate("BARRA.setSide('left')"); pg.reload(); ready(pg)
            assert not pg.is_visible("#dfiles"), "hidden when it was left hidden"
            pg.evaluate("localStorage.setItem('mzlab.bar.side','bogus'); localStorage.setItem('mzlab.bar.lr', JSON.stringify({tab:'calc', pinned:true, open:true, w:0}))"); pg.reload(); ready(pg)
            st = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.bar.lr'))"); assert "pinned" not in st and st["w"] == 280 and pg.evaluate("localStorage.getItem('mzlab.bar.side')") == "left", st
            pg.evaluate("localStorage.setItem('mzlab.bar.lr', JSON.stringify({tab:'file', open:true, w:99999}))"); pg.reload(); ready(pg)
            assert pg.evaluate("BARRA.width") <= 560, "a width out of range goes back to the default"
            pg.evaluate("localStorage.removeItem('mzlab.bar.lr'); localStorage.removeItem('mzlab.bar.side')"); pg.reload(); ready(pg)
            assert pg.is_visible("#dfiles"), "first start: open"
        step("state remembered after reload (open, side, width, tool); old states (pinned, bad side, width 0 or huge) are cleaned", ricorda)

        def widths():
            # the richest level that fits: words on every button from 1280 px; a narrower bar loses words, then groups (still available in Search), never a button cut or wrapped
            for panel in (False, True):
                pg.evaluate("BARRA.show('file',{noFocus:true})" if panel else "BARRA.close(false)")
                for w, h in ((1280, 800), (1440, 900), (1500, 1000), (1680, 1000), (1024, 1366), (1366, 1024), (900, 900), (820, 1180), (834, 1194), (1180, 820)):
                    resize(w, h)
                    f = pg.evaluate(FIT)
                    assert f["rows"] <= 6 and f["hh"] < 70, (w, panel, f)
                    assert not f["clipped"] and not f["cut"] and f["wrapped"] == 0, (w, panel, f)
                    if w >= 1280: assert f["lvl"] == "all" and not f["dropped"], (w, panel, f)
                    assert pg.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth") <= 1, (w, panel)
                    names = pg.evaluate("[...document.querySelectorAll('#stbar .tb')].filter(b=>!b.hidden&&b.offsetParent).map(b=>b.getAttribute('aria-label'))"); assert all(names), (w, names)
                    if f["dropped"]:
                        txt = open_search(pg)
                        for d in f["dropped"].split(","):      # a menu (Scan) is listed by its items
                            names = pg.evaluate("d => (BARRA.byId(d).items ? BARRA.notInBar().filter(c => c.item === d) : [BARRA.byId(d)]).map(c => BARRA.name(c))", d)
                            assert names and all(n in txt for n in names), (w, d, names, txt)
                        pg.keyboard.press("Escape")
            pg.evaluate("BARRA.close(false)"); pg.set_viewport_size({"width": 1500, "height": 1000})
        step("measured labels: words on every button from 1280 px, fewer words then fewer groups below, nothing wrapped or cut (with and without the panel, iPad included); the rest is in Search", widths)

        def union():
            # every tool of the bar is a button or a row of the empty Search, at each width (the PubChem and BioTransformer links are in neither)
            for w, h in ((390, 800), (600, 800), (900, 900), (1440, 900)):
                resize(w, h)
                r = pg.evaluate("""(() => { const bar = document.querySelector('#stbar'), on = new Set([...bar.querySelectorAll('[data-cmd]')].filter(b => !b.hidden && b.offsetParent).map(b => b.dataset.cmd));
                  [...bar.querySelectorAll('[data-cmd-main]')].filter(b => b.offsetParent).forEach(b => BARRA.byId(b.dataset.cmdMain).items.forEach(i => on.add(i)));
                  const out = new Set(BARRA.notInBar().map(c => c.id));
                  return { miss: BARRA.commands.filter(c => !c.hr && !c.item && !c.items && !c.link && (c.bar === undefined || c.bar === "end" || c.link) && BARRA.visible(c) && (!c.onBar || c.onBar()) && !on.has(c.id) && !out.has(c.id)).map(c => c.id), out: [...out] }; })()""")
                assert not r["miss"], (w, r)
                txt = open_search(pg)
                for d in r["out"]: assert pg.evaluate(f"BARRA.name(BARRA.byId('{d}'))") in txt, (w, d, txt)
                pg.keyboard.press("Escape")
            resize(1500, 1000)
        step("at 390, 600, 900 and 1440 px every tool of the bar is a button or a row of the empty Search", union)

        def preferenza():
            resize(1500, 1000); wait_for_js(pg, "document.documentElement.dataset.barLab === 'all'")
            assert pg.evaluate("typeof BARRA.setLabels") == "undefined" and pg.evaluate(FIT)["lvl"] == "all"
            pg.click("#np-set"); pg.wait_for_selector("#uipset"); assert pg.locator("#uip-etich").count() == 0, "no labels option in the settings"
            pg.keyboard.press("Escape")
            pg.evaluate("localStorage.setItem('mzlab.bar.labels','hidden')"); pg.reload(); ready(pg)
            assert pg.evaluate(FIT)["lvl"] == "all", "an old saved value is ignored: the labels follow the width"
            resize(1024, 800)
            f = pg.evaluate(FIT); assert not f["clipped"] and f["wrapped"] == 0, f
            pg.evaluate("localStorage.removeItem('mzlab.bar.labels')"); resize(1500, 1000)
            assert pg.evaluate("BARRA.fitStats.max") < 50
        step("labels are always automatic: no option in the settings, an old saved value is ignored", preferenza)

        def drawing_view():
            pg.click("#nav [data-v=draw]"); gone("#stbar [data-cmd=file]")
            assert not pg.is_visible("#stbar [data-cmd=file]"), "no File outside the Data view"
            pg.click("#np-pt"); wait_for_js(pg, "document.querySelector('#refdlg').open"); assert pg.evaluate("document.querySelector('#refdlg').open"), "in Drawing the tools are the windows of before"
            pg.evaluate("document.querySelector('#refdlg').close()")
            pg.click("#np-calc2"); shown("#calcdlg"); assert pg.is_visible("#calcdlg") and pg.evaluate("!BARRA.open"), "in Drawing the calculator is the drop-down"
            pg.click("#np-calc2"); gone("#calcdlg"); assert not pg.is_visible("#calcdlg")
            pg.click("#nav [data-v=data]"); shown("#stbar [data-cmd=file]"); assert pg.is_visible("#stbar [data-cmd=file]")
        step("in Drawing the same buttons open the windows of before; File only in the Data view", drawing_view)

        # ------------------------------------------------------------------ high resolution
        pg.evaluate("fetch('api/new',{method:'POST',body:JSON.stringify({fresh:true})})"); pg.reload(); ready(pg)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)

        def hr_bar():
            ids = pg.evaluate("[...document.querySelectorAll('#stbar button[data-cmd],#stbar [data-cmd-main]')].filter(b=>!b.hidden&&b.offsetParent).map(b=>b.dataset.cmd||b.dataset.cmdMain)")
            assert ids == ["file", "libraries", "addloss", "qaqc", "ptable", "scan", "form", "idn", "search"], ids
            pg.set_viewport_size({"width": 1800, "height": 1000}); wait_for_js(pg, "document.documentElement.dataset.barLab === 'all'")        # the words need room: the panel pill takes its own word from the bar
            lab = pg.evaluate("[...document.querySelectorAll('#stbar button.tb')].filter(b=>!b.hidden&&b.offsetParent).map(b=>b.innerText.trim()).filter(Boolean)")
            assert all(x in lab for x in ("Scan", "Formulas", "Libraries")) and any("MS²" in x for x in lab), lab         # the HR group keeps its words as long as the main tools do
            assert "·" not in " ".join(lab) and not any(x.isupper() and len(x) == 3 for x in lab), lab
            assert pg.evaluate("document.querySelector('#stbar [data-hrgrp]').offsetParent !== null"), "separator before the HR group"
            for w in (1280, 1440, 1680):
                resize(w, 900)
                f = pg.evaluate(FIT); assert f["rows"] <= 6 and not f["clipped"] and not f["cut"] and f["wrapped"] == 0, (w, f)
            for w in (900, 1024):
                resize(w, 900)
                f = pg.evaluate(FIT); assert not f["clipped"] and not f["cut"] and f["wrapped"] == 0, (w, f)
            resize(1500, 1000)
        step("HR: same bar plus Scan ▾, Formulas ▾, MS² search after a separator, in words (no HDR/LST…), fits at every width", hr_bar)

        def overflow():
            resize(500, 800)
            pg.evaluate("Q('#stbar').style.maxWidth = '156px'; BARRA.fit()")
            anchor = pg.locator("#stbar [data-cmd=more]")
            anchor.press("Enter"); shown("#stmenu")
            rows = pg.locator("#stmenu [role^=menuitem]")
            ids = rows.evaluate_all("bs => bs.map(b => b.dataset.cmd)")
            assert len(ids) == len(set(ids)) and {"hdr", "lst", "alb", "gra"}.issubset(ids), ids
            assert "libs" not in ids and "lists" not in ids, ids
            assert rows.evaluate_all("bs => bs.every(b => b.innerText.includes(BARRA.name(BARRA.byId(b.dataset.cmd))))"), ids
            assert pg.get_attribute("#stmenu [data-cmd=gra]", "aria-disabled") == "true"
            pg.keyboard.press("Home"); pg.keyboard.press("ArrowDown")
            assert rows.nth(1).evaluate("b => document.activeElement === b")
            pg.keyboard.press("Escape"); gone("#stmenu")
            assert anchor.evaluate("b => b === document.activeElement && b.getAttribute('aria-expanded') === 'false'")
            pg.evaluate("Q('#stbar').style.maxWidth = ''; BARRA.fit()")
            resize(1500, 1000)
        step("HR overflow exposes full command names, retains disabled states and returns focus on Escape", overflow)

        def hr_menu():
            pg.focus("#stbar [data-cmd-car=scan]"); pg.keyboard.press("ArrowDown"); pg.wait_for_selector("#stmenu")
            items = pg.evaluate("[...document.querySelectorAll('#stmenu [role^=menuitem]')].map(b=>b.innerText.trim())")
            assert items == ["Header of the scan", "List of the scans", "Precursor tree", "Fragmentation graph"], items
            assert pg.evaluate("document.querySelector('#stmenu [role^=menuitem]:last-child').getAttribute('aria-disabled')") == "true", "the graph needs one MSn infusion open alone: grey, with the reason"
            pg.keyboard.press("ArrowDown"); pg.keyboard.press("Enter"); shown("#hrinfo"); wait_for_js(pg, "BARRA.curTab === 'lst' && document.querySelector('#sb-title').innerText.startsWith('List of the scans')")
            assert pg.is_visible("#hrinfo") and pg.evaluate("BARRA.curTab") == "lst" and pg.inner_text("#sb-title").startswith("List of the scans")
            assert pg.evaluate("document.querySelector('#stbar [data-cmd-main=scan]').getAttribute('aria-label')") == "Scan: List of the scans"
            assert pg.get_attribute("#stbar [data-cmd-main=scan]", "aria-pressed") == "true"
            pg.keyboard.press("Escape"); frames(pg, 3)
            if pg.is_visible("#dfiles"): close_side(pg)
            gone("#dfiles")
            pg.click("#stbar [data-cmd-main=scan]"); shown("#hrinfo"); wait_for_js(pg, "BARRA.curTab === 'lst'")
            assert pg.is_visible("#hrinfo") and pg.evaluate("BARRA.curTab") == "lst", "a click on the button reopens the last chosen item"
            pg.click("#stbar [data-cmd-car=scan]"); pg.wait_for_selector("#stmenu")
            assert pg.evaluate("document.querySelector('#stmenu [aria-checked=true]').innerText.trim()") == "List of the scans"
            pg.keyboard.press("Escape"); gone("#stmenu")
            pg.click("#stbar [data-cmd-car=form]"); pg.wait_for_selector("#stmenu")
            items = pg.evaluate("[...document.querySelectorAll('#stmenu [role^=menuitem]')].map(b=>b.innerText.trim())"); assert items == ["Elemental composition", "Isotope simulation"], items
            pg.click("#stmenu [role^=menuitem] >> nth=1"); shown("#hrinfo"); wait_for_js(pg, "BARRA.curTab === 'iso'")
            assert pg.evaluate("BARRA.curTab") == "iso" and pg.is_visible("#hrinfo")
            pg.click("#stbar [data-cmd=idn]"); shown("#hrinfo"); wait_for_js(pg, "BARRA.curTab === 'idn'"); assert pg.evaluate("BARRA.curTab") == "idn" and pg.is_visible("#hrinfo")
            pg.click("#stbar [data-cmd=idn]"); wait_for_js(pg, "BARRA.curTab === 'iso'"); assert pg.is_visible("#hrinfo"), "a second click goes back to the previous tool"
            for t in ("hdr", "lst", "cmp"):
                pg.evaluate(f"BARRA.setTab('{t}')"); shown("#hrinfo"); wait_for_js(pg, f"BARRA.curTab === '{t}'"); assert pg.is_visible("#hrinfo") and pg.evaluate("BARRA.curTab") == t, t
            close_side(pg)
        step("HR menus from the keyboard (↓ opens, ↓ Enter chooses), last item kept on the button and reopened by a click, 5 tools in all", hr_menu)

        def hr_stato():
            pg.click("#stbar [data-cmd=addloss]"); pg.evaluate("BARRA.setWidth(400)")
            hr = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.bar.hr'))"); lr = pg.evaluate("JSON.parse(localStorage.getItem('mzlab.bar.lr')||'null')")
            assert hr["open"] and hr["w"] == 400 and hr["tab"] == "addloss" and hr["last"]["scan"] == "lst" and hr["last"]["form"] == "iso", hr
            assert lr is None or lr.get("w") != 400, "LR and HR keep separate states"
            close_side(pg)
        step("HR state in mzlab.bar.hr (pinned, width, tool, last item of each menu), separate from LR", hr_stato)

        # ------------------------------------------------------------------ narrow windows, iPad, phone
        def narrow():
            resize(1500, 1000)
            pg.evaluate("BARRA.setTab('calc',{noFocus:true})"); wait_for_js(pg, "BARRA.open && !BARRA.sheet && BARRA.curTab === 'addloss' && BARRA.isOpen('calc')")
            assert pg.evaluate("BARRA.open && !BARRA.sheet")
            pg.set_viewport_size({"width": 800, "height": 900})
            wait_for_js(pg, "!BARRA.open")           # below 1100 px the side panel closes by itself; the tool button gives it back, as a sheet
            pg.evaluate("BARRA.setTab('adducts',{noFocus:true})"); wait_for_js(pg, "BARRA.open && BARRA.sheet")
            assert pg.is_visible("#dfiles") and pg.evaluate("BARRA.sheet") and not pg.is_visible("#dpanels"), "below 900 px the panel is a sheet that replaces the workspace"
            assert pg.evaluate("document.querySelector('#dfiles').getBoundingClientRect().width") >= 800 - 30 and pg.is_visible("#sb-x")
            assert pg.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth") <= 1
            pg.keyboard.press("Escape"); gone("#dfiles"); shown("#dpanels")
            assert not pg.is_visible("#dfiles") and pg.is_visible("#dpanels")
            pg.evaluate("localStorage.removeItem('mzlab.bar.hr')"); pg.set_viewport_size({"width": 1500, "height": 1000})
        step("under 900 px the panel is a sheet (replaces the workspace, × and Esc give it back)", narrow)

        def ipad():
            for w, h in ((1024, 1366), (1366, 1024), (834, 1194), (1180, 820)):
                ctx = r.b.new_context(viewport={"width": w, "height": h}, has_touch=True, is_mobile=True, reduced_motion="reduce")
                q = ctx.new_page(); q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
                q.goto(f"http://127.0.0.1:{r.port}/"); ready(q)
                try:
                    stage(q, [EX]); q.click("text=Load data"); ready(q); q.wait_for_function("typeof E !== 'undefined' && E.files.length>=1", timeout=60000); ready(q)     # the session lives in the browser: a new context opens the file itself
                    q.evaluate("window.scrollTo(0,0)")
                    f = q.evaluate(FIT); assert not f["clipped"] and not f["cut"] and f["wrapped"] == 0, (w, f)
                    small = q.evaluate("[...document.querySelectorAll('#stbar .tb')].filter(b=>!b.hidden&&b.offsetParent).filter(b=>{const r=b.getBoundingClientRect();return r.width<39.5||r.height<39.5}).map(b=>b.dataset.cmd||b.dataset.cmdMain||b.dataset.cmdCar)")
                    assert not small, (w, small)
                    q.tap("#stbar [data-cmd=libraries]"); shown("#stmenu", q)
                    q.tap("#stmenu [data-cmd=lists]"); shown("#sb-panel-lists", q)
                    assert q.evaluate("BARRA.curTab === 'lists'")
                    q.evaluate("BARRA.close(false)"); gone("#dfiles", q)
                    q.evaluate("BARRA.setTab('file',{noFocus:true})"); shown("#dfiles", q); wait_for_js(q, "BARRA.open")
                    assert q.is_visible("#dfiles") and (w > 900) == (not q.evaluate("BARRA.sheet")), (w, "iPad: docked when landscape, a sheet when portrait")
                    big = q.evaluate("[...document.querySelectorAll('#sb-header button')].filter(b=>b.offsetParent).filter(b=>{const r=b.getBoundingClientRect();return r.width<39.5||r.height<39.5}).length"); assert big == 0, big
                    n0 = q.evaluate("BARRA.fitStats.n"); q.set_viewport_size({"width": h, "height": w}); wait_for_js(q, f"window.innerWidth === {h} && BARRA.fitStats.n > {n0}")           # rotation
                    wait_for_js(q, "E.panels.filter(p=>p.el&&!p.el.classList.contains('max')).every(p=>p.x+p.w-document.getElementById('dpanels').clientWidth <= 2)")
                    ov = q.evaluate("[document.documentElement.scrollWidth - document.documentElement.clientWidth, E.panels.filter(p=>p.el&&!p.el.classList.contains('max')).map(p=>p.x+p.w-document.getElementById('dpanels').clientWidth).reduce((m,v)=>Math.max(m,v),-9)]")
                    assert ov[0] <= 1 and ov[1] <= 2, (w, ov)
                    f = q.evaluate(FIT); assert not f["clipped"] and not f["cut"] and f["wrapped"] == 0, (h, f)
                finally:
                    ctx.close()
        step("iPad 1024×1366 and 1366×1024 (touch): buttons ≥ 40 px, the panel is only a drawer, rotation leaves charts and bar whole", ipad)

        def phone():
            ctx = r.b.new_context(viewport={"width": 390, "height": 844}, has_touch=True, is_mobile=True, reduced_motion="reduce")
            q = ctx.new_page(); q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            q.goto(f"http://127.0.0.1:{r.port}/?telefono=0"); ready(q)
            try:
                stage(q, [EX]); q.click("text=Load data"); ready(q); q.wait_for_function("typeof E !== 'undefined' && E.files.length>=1", timeout=60000); ready(q)     # the session lives in the browser: a new context opens the file itself
                assert q.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth") <= 1, "the page does not scroll sideways"
                q.evaluate("Q('#stbar').style.maxWidth = '180px'; BARRA.fit()")
                vis = q.evaluate("[...document.querySelectorAll('#stbar > button[data-cmd],#stbar [data-cmd-main]')].filter(b=>!b.hidden&&b.offsetParent).map(b=>b.dataset.cmd||b.dataset.cmdMain)")
                assert vis == ["file", "libraries", "more", "search"], vis      # the Scan menu of a scanned file joins Adducts and Periodic table in «More»
                q.tap("#stbar [data-cmd=more]"); shown("#stmenu", q)
                q.tap("#stmenu [data-cmd=ptable]"); shown("#refdlg[open]", q)
                q.keyboard.press("Escape"); gone("#refdlg", q)
                t = open_search(q); assert "Adducts & losses" in t and "Periodic table" in t and "PubChem" not in t, t
                search_run(q, "Adducts & losses"); shown("#calcdlg", q); wait_for_js(q, "document.querySelector('#dfiles').getBoundingClientRect().width <= 391")
                assert q.is_visible("#calcdlg") and q.evaluate("document.querySelector('#dfiles').getBoundingClientRect().width") <= 390 + 1
                q.evaluate("BARRA.close(false)")
                assert q.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth") <= 1
            finally:
                ctx.close()
        step("phone (?telefono=0, 390 px): Files, Libraries, Chemistry and Search, page does not break", phone)

        # ------------------------------------------------------------------ command palette and keyboard
        resize(1500, 1000)
        def palette_search():
            pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
            assert pg.get_attribute("#paletta", "role") == "dialog" and pg.get_attribute("#pal-in", "role") == "combobox" and pg.get_attribute("#pal-l", "role") == "listbox"
            assert pg.evaluate("document.activeElement.id") == "pal-in"
            pg.keyboard.type("isotop"); wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Isotope simulation')")
            t = pg.inner_text("#pal-l"); assert "Isotope simulation" in t, t
            pg.keyboard.press("Control+a"); pg.keyboard.type("CALCUL"); wait_for_js(pg, "(document.querySelector('#pal-o-0') || {innerText: ''}).innerText.includes('Calculator')")
            assert pg.inner_text("#pal-l #pal-o-0").startswith("Calculator") or "Calculator" in pg.inner_text("#pal-o-0"), pg.inner_text("#pal-l")
            pg.keyboard.press("Control+a"); pg.keyboard.type("loss"); wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Adducts & losses')"); assert "Adducts & losses" in pg.inner_text("#pal-l")       # singular finds the plural entry through its keywords
            pg.keyboard.press("Control+a"); pg.keyboard.type("zzzzqq"); wait_for_js(pg, "document.querySelector('#paletta').innerText.includes('Nothing found')"); assert "Nothing found" in pg.inner_text("#paletta")
            pg.keyboard.press("Control+a"); pg.keyboard.type("method"); wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('Acquisition method')"); assert "Acquisition method" in pg.inner_text("#pal-l")
            pg.keyboard.press("Control+a"); pg.keyboard.type("panel"); wait_for_js(pg, "document.querySelectorAll('#pal-l li[role=option]').length >= 3")
            assert pg.locator("#pal-l li[role=option]").count() >= 3, "several matches: the side of the panel, pin"
            n0 = pg.evaluate("document.querySelector('#pal-in').getAttribute('aria-activedescendant')"); pg.keyboard.press("ArrowDown")
            assert pg.evaluate("document.querySelector('#pal-in').getAttribute('aria-activedescendant')") != n0 and pg.evaluate("document.querySelectorAll('#pal-l [aria-selected=true]').length") == 1
            pg.keyboard.press("Escape"); gone("#paletta"); assert not pg.is_visible("#paletta")
            pg.click("#tb-search"); pg.wait_for_selector("#paletta:not([hidden])"); pg.keyboard.type("calcul"); pg.keyboard.press("Enter"); gone("#paletta"); shown("#calcdlg"); wait_for_js(pg, "BARRA.curTab === 'addloss'")
            assert not pg.is_visible("#paletta") and pg.evaluate("BARRA.curTab") == "addloss" and pg.is_visible("#calcdlg"), "Enter runs the command"
            pg.keyboard.press("Escape"); frames(pg, 3)
            if pg.is_visible("#dfiles"): close_side(pg)
            gone("#dfiles")
        step("palette: Ctrl+K or 🔍, finds «isotop» and «calcul» without accents, partial words, ↑↓ Enter Esc, dialog/combobox/listbox", palette_search)

        def palette_hr():
            pg.keyboard.press("Control+k"); pg.keyboard.type("isotop"); wait_for_js(pg, "document.querySelector('#pal-l').innerText.includes('High resolution')")
            assert "Isotope simulation" in pg.inner_text("#pal-l") and "High resolution" in pg.inner_text("#pal-l")
            pg.keyboard.press("Enter"); shown("#hrinfo"); wait_for_js(pg, "BARRA.curTab === 'iso'")
            assert pg.evaluate("BARRA.curTab") == "iso" and pg.is_visible("#hrinfo")
            close_side(pg); pg.keyboard.press("Control+k"); pg.keyboard.type("panel on left"); pg.keyboard.press("Enter"); gone("#paletta"); wait_for_js(pg, "BARRA.side === 'left'")
            assert pg.evaluate("BARRA.side") == "left"
            pg.keyboard.press("Control+k"); pg.keyboard.type("panel on right"); pg.keyboard.press("Enter"); gone("#paletta"); wait_for_js(pg, "BARRA.side === 'right'"); assert pg.evaluate("BARRA.side") == "right"
            pg.evaluate("BARRA.setSide('left')")
        step("palette in HR: the HR items are there («Panel on left / right» too), Enter opens the panel", palette_hr)

        def tastiera():
            pg.evaluate("BARRA.close(false)")
            pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("Alt+0"); wait_for_js(pg, "!!document.activeElement.closest('#stbar')")
            assert pg.evaluate("!!document.activeElement.closest('#stbar')"), "Alt+0 reaches the bar"
            a = pg.evaluate("document.activeElement.dataset.cmd||document.activeElement.dataset.cmdMain")
            pg.keyboard.press("ArrowRight"); b = pg.evaluate("document.activeElement.dataset.cmd||document.activeElement.dataset.cmdMain||document.activeElement.dataset.cmdCar"); assert a != b
            pg.keyboard.press("End"); assert pg.evaluate("document.activeElement.dataset.cmd") == "search"
            pg.keyboard.press("Home"); assert pg.evaluate("document.activeElement.dataset.cmd") == "file"
            assert pg.evaluate("document.querySelectorAll('#stbar .tb[tabindex=\"0\"]').length") == 1, "roving tabindex"
            pg.keyboard.press("Escape"); assert pg.evaluate("!document.activeElement.closest('#stbar')"), "Esc goes back where the focus was"
            pg.keyboard.press("F6"); assert pg.evaluate("!!document.activeElement.closest('#stbar')"), "F6 reaches the bar too"
            pg.keyboard.press("Escape")
            # the arrows of the chromatograms are not taken by the bar when the focus is on a graph
            pg.evaluate("setActive(E.panels.find(p=>p.type==='chrom'))")
            box = pg.locator(".pnl.chrom canvas").first.bounding_box(); pg.mouse.click(box["x"] + box["width"] * 0.4, box["y"] + box["height"] * 0.5); frames(pg, 3)
            c0 = pg.evaluate("E.active.cur"); pg.keyboard.press("ArrowRight"); wait_for_js(pg, f"E.active.cur !== {json.dumps(c0)}")
            assert pg.evaluate("E.active.cur") != c0 and not pg.evaluate("!!document.activeElement.closest('#stbar')"), "← → move the cursor of the chromatogram"
        step("keyboard: Alt+0 / F6 reach the bar, arrows Home End inside it (roving tabindex), Esc goes back; arrows of the chromatograms unchanged", tastiera)

        r.close()
except Exception as e:
    steps.append(("setup", "FAIL " + str(e)[:400]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for n, s in steps) else 0)
