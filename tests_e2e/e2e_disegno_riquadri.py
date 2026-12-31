"""Draw side cards (disegno-riquadri.js). Search and export stay visible, with Molecule selected.
Canvas tools reveal their controls on demand. Individual cards respond to click, Enter and Space.
Folds survive reload, including <details>. Check tooltips and hidden descriptions, opening on a result,
hiding the sidebar, and restoring the labels card after the Draw tour."""
# covers: mzlab/web/disegno-riquadri.js, mzlab/web/disegno-sottostruttura.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
KJ = "document.querySelector('#kframe').contentWindow.ketcher"
STATE = """[...document.querySelectorAll('#v-draw aside .card:not([hidden]):not(#quick-card)')].map(c => [c.id, c.tagName === 'DETAILS' ? c.open
  : c.querySelector('.rq-tg').getAttribute('aria-expanded') === 'true', c.getBoundingClientRect().height])"""
exp = lambda pg, cid: pg.get_attribute(f"#{cid} .rq-tg", "aria-expanded")
r = Run(port=8981, wd="/tmp/wd_disegno_riquadri")
try:
    with sync_playwright() as p:
        pg = r.page(p, draw_cards=True); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready()) && !!document.querySelector('#chk-card .rq-tg') && !!document.querySelector('#cip-card .rq-tg')", timeout=60000)
        wait_for_js(pg, "document.querySelector('#anal-card').hidden")
        def defaults():
            st = pg.evaluate(STATE); ids = [s[0] for s in st]
            opened = [s[0] for s in st if s[1]]; rest = [s for s in st if not s[1]]
            assert opened == ["exp-card"] and "anal-card" not in ids, st
            assert {"lb-card", "prop-card", "cut-card", "mech-card", "chk-card", "cip-card", "keys-card", "tools-card"} <= {s[0] for s in rest}, st
            assert all(s[2] < 60 for s in rest), st                                       # a folded card is its title row
            grp = pg.evaluate("[...document.querySelectorAll('#an-grp > .card:not([hidden])')].map(c => c.id)")
            assert grp[:1] == ["prop-card"] and not {"cip-card", "chk-card", "sub-card"} & set(grp), grp   # the rare cards are in the Editor menu
            assert pg.get_by_role("tablist", name="Analyze the structure").is_visible()
            assert pg.get_by_role("tab", name="Molecule", selected=True).is_visible()
            assert not pg.is_visible("#anal-card") and not pg.is_visible("#lb-card")
            assert not pg.is_visible("#cut-card") and not pg.is_visible("#mech-card")
            want = ["keys-card", "tools-card", "lb-card", "sub-card", "chk-card", "cip-card", "exp-card"]
            assert [i for i in ids if i in want] == [i for i in want if i in ids] and ids[-1] == "exp-card", ids   # the Editor menu, then export, in tab order
            assert pg.is_visible("#ex-smi") and pg.is_visible("#ex-open") and not pg.is_visible("#cut-line") and not pg.is_visible("#lb-f")
            assert pg.locator("#quick-card .rq-tg, #quick-card h2").count() == 0 and "Quick draw" not in pg.inner_text("#quick-card"), "the compound search has no header and no fold"
            assert pg.get_attribute("#cut-card .rq-tg", "aria-label") == "Expand the «Bond cuts» panel"
        step("first visit: the compound search without a header, export visible, the analysis hidden on an empty canvas", defaults)
        def footer():
            pg.click("#draw-editor")
            assert pg.is_visible("#tools-card summary") and pg.is_visible("#lb-card .rq-tg") and not pg.is_visible("#lb-f")
            assert all(pg.is_visible(s) for s in ("#chk-card .rq-tg", "#cip-card .rq-tg")), "the check and the stereodescriptors are in the menu"
            pg.focus("#tools-card summary"); pg.keyboard.press("Escape")
            assert pg.evaluate("document.activeElement.id") == "draw-editor"
            assert not pg.is_visible("#tools-card summary")
            pg.click("#draw-editor"); pg.click("#lb-card .rq-tg")
            assert pg.is_visible("#lb-f") and pg.is_visible("#keys-card summary"), "opening Labels keeps the menu"
            pg.focus("#lb-f"); pg.keyboard.press("Escape")
            assert pg.evaluate("document.activeElement.id") == "draw-editor" and not pg.is_visible("#lb-f")
            pg.evaluate("localStorage.removeItem('mzlab.draw.tabs')")
        step("the Editor menu holds the rare cards and Escape restores focus", footer)
        def repeat_editor():
            size = pg.viewport_size
            try:
                pg.set_viewport_size({"width": 1280, "height": 520})
                editor = pg.locator("#draw-editor")
                editor.scroll_into_view_if_needed()
                rect = editor.bounding_box()
                point = rect["x"] + rect["width"] / 2, rect["y"] + rect["height"] / 2
                pg.mouse.click(*point)
                pg.wait_for_selector("#draw-editor-body")
                pg.mouse.click(*point)
                assert editor.get_attribute("aria-expanded") == "false"
                assert not pg.is_visible("#ex-dlg")
                editor.press("Enter")
                pg.wait_for_selector("#draw-editor-body")
                pg.click("#ex-open")
                pg.wait_for_selector("#ex-dlg[open]")
                pg.keyboard.press("Escape")
                pg.wait_for_selector("#ex-dlg", state="hidden")
            finally:
                pg.set_viewport_size(size)
        step("short window: repeat Editor in place and open Export deliberately", repeat_editor)
        def no_prose():
            for cid, key in (("cut-card", "draw.cut.help"), ("mech-card", "draw.mech.help"), ("cip-card", "draw.cip.intro")):
                txt = pg.evaluate(f"I18N.t('{key}')")
                assert pg.get_attribute(f"#{cid} .rq-h", "title").startswith(txt), cid
                d = pg.get_attribute(f"#{cid} .rq-tg", "aria-describedby").split()[0]
                assert pg.evaluate(f"document.getElementById('{d}').textContent") == txt and pg.evaluate(f"getComputedStyle(document.getElementById('{d}')).clip") != "auto", cid
            assert "right-click" in pg.get_attribute("#cut-card .rq-h", "title") and "of form only" in pg.get_attribute("#mech-card .rq-h", "title")
            for cid in ("cut-card", "mech-card"):
                pg.evaluate("id => document.dispatchEvent(new CustomEvent('mzlab-card-open', {detail: document.getElementById(id)}))", cid)
                assert pg.is_visible(f"#{cid}-b") and exp(pg, cid) == "true"
                assert not pg.locator(f"#{cid}-b p:visible").count()
                toggle = pg.locator(f"#{cid} .rq-tg")
                b = toggle.bounding_box()
                assert b and b["height"] >= 24 and b["width"] >= 24, b
                toggle.click()
                assert exp(pg, cid) == "false" and not pg.is_visible(f"#{cid}-b")
        step("the explanations are header tooltips and hidden descriptions, never visible paragraphs", no_prose)
        def click():
            pg.evaluate("document.dispatchEvent(new CustomEvent('mzlab-card-open', {detail: document.querySelector('#cut-card')}))")
            pg.click("#cut-card .rq-tg")
            assert exp(pg, "cut-card") == "false"
            pg.click("#cut-card .rq-tg")
            assert exp(pg, "cut-card") == "true" and pg.is_visible("#cut-line") and pg.get_attribute("#cut-card .rq-tg", "aria-label").startswith("Collapse")
            pg.click("#cut-card .rq-tg")
            assert exp(pg, "cut-card") == "false" and not pg.is_visible("#cut-line")
            pg.click("#draw-structure")
            assert pg.locator("#anal-card > summary").is_hidden()
        step("a click opens and folds a card; inline analysis has no fold", click)
        def keyboard():
            pg.evaluate("document.dispatchEvent(new CustomEvent('mzlab-card-open', {detail: document.querySelector('#mech-card')}))")
            pg.focus("#mech-card .rq-tg"); pg.keyboard.press("Enter")
            assert exp(pg, "mech-card") == "false" and not pg.is_visible("#mech-arrow")
            pg.keyboard.press("Enter")
            assert exp(pg, "mech-card") == "true" and pg.is_visible("#mech-arrow")
            pg.keyboard.press("Space"); assert exp(pg, "mech-card") == "false" and not pg.is_visible("#mech-arrow")
            pg.keyboard.press("Space"); assert exp(pg, "mech-card") == "true"
        step("Enter and Space toggle the focused card", keyboard)
        def reload():
            pg.click("#draw-structure")
            pg.click("#prop-card .rq-tg"); assert exp(pg, "prop-card") == "true"
            pg.click("#prop-card .rq-tg"); assert exp(pg, "prop-card") == "false"
            pg.reload(); wait_for_js(pg, "!!document.querySelector('#v-draw aside[data-rq]')", timeout=60000)
            assert exp(pg, "prop-card") == "false" and exp(pg, "mech-card") == "true" and exp(pg, "cut-card") == "false" and pg.is_visible("#ex-smi")
            assert pg.locator("#anal-card > summary").is_hidden()
            assert pg.get_attribute("#prop-card .rq-tg", "aria-label").startswith("Expand")
            pg.click("#prop-card .rq-tg")
            pg.evaluate("document.dispatchEvent(new CustomEvent('mzlab-card-open', {detail: document.querySelector('#mech-card')}))")
            assert pg.is_visible("#mech-arrow")
            pg.click("#mech-card .rq-tg")
            pg.click("#draw-structure")
            assert pg.locator("#anal-card > summary").is_hidden()
        step("the choice is remembered after a reload", reload)
        def result():
            pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
            assert exp(pg, "chk-card") == "false"
            pg.evaluate(f"{KJ}.setMolecule('CCO')"); wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 3")
            pg.evaluate("import('./static/disegno-verifica.js').then(m => m.checkNow())")      # «Controlla»: its status line is the result
            wait_for_js(pg, "document.querySelector('#chk-card .rq-tg').getAttribute('aria-expanded') === 'true'", timeout=30000)
            open_editor(pg); pg.click("#chk-card .rq-tg"); assert exp(pg, "chk-card") == "false"
            pg.reload(); wait_for_js(pg, "!!document.querySelector('#v-draw aside[data-rq]')", timeout=60000)
            assert exp(pg, "chk-card") == "false"                                          # opened by a result, not by the student: not stored
        step("a result in a folded card opens it, without storing it", result)
        def hide_all():
            pg.click("#sb-toggle"); wait_for_js(pg, "document.getElementById('v-draw').classList.contains('noside')")
            assert pg.evaluate("document.getElementById('v-draw').classList.contains('noside')") and not pg.is_visible("#quick-card")
            pg.click("#sb-toggle"); wait_for_js(pg, "!document.getElementById('v-draw').classList.contains('noside')")
            assert pg.is_visible("#quick-card") and pg.is_visible("#ex-smi") and exp(pg, "lb-card") == "false"
        step("«Hide panels» still hides and shows them all, the folds kept", hide_all)
        def same_icons():
            # at 1280 px the frame grows by the width of the cards when they hide: the editor buttons must keep their size
            KTZ = "getComputedStyle(document.querySelector('#kframe').contentDocument.documentElement).getPropertyValue('--ktz')"
            pg.set_viewport_size({"width": 1280, "height": 900}); wait_for_js(pg, "document.querySelector('#kframe').contentWindow.innerWidth < 1000"); frames(pg, 8)
            before = pg.evaluate(KTZ)
            pg.click("#sb-toggle"); wait_for_js(pg, "document.querySelector('#kframe').contentWindow.innerWidth > 1200"); frames(pg, 8)
            after = pg.evaluate(KTZ)
            pg.click("#sb-toggle"); wait_for_js(pg, "!document.getElementById('v-draw').classList.contains('noside')")
            pg.set_viewport_size({"width": 1440, "height": 900}); frames(pg, 2)
            assert before and before == after, (before, after)
        step("hiding the cards does not enlarge the editor icons", same_icons)
        def tour():
            pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
            pg.evaluate("TOUR.disegno()"); wait_for_js(pg, "!!document.getElementById('tour-dialog')")
            for _ in range(3): pg.evaluate("TOUR.avanti()")
            wait_for_js(pg, "document.querySelector('#lb-card .rq-tg').getAttribute('aria-expanded') === 'true'")
            assert pg.evaluate("TOUR.active") and pg.inner_text("#tour-dialog h3"), "tour"
            assert exp(pg, "lb-card") == "true" and pg.is_visible("#lb-f"), "labels step: card not opened"
            pg.evaluate("TOUR.avanti()"); wait_for_js(pg, "document.querySelector('#lb-card .rq-tg').getAttribute('aria-expanded') === 'false'")
            assert exp(pg, "lb-card") == "false", "labels card not folded again"
            pg.keyboard.press("Escape"); wait_for_js(pg, "!TOUR.active")
            assert "lb-card" not in (pg.evaluate("localStorage.getItem('mzlab.draw.tabs')") or "")
        step("the tour opens the folded labels card for its step and folds it again", tour)
        def english():
            pg.goto(f"http://127.0.0.1:{r.port}/#/draw"); wait_for_js(pg, "!!document.querySelector('#v-draw aside[data-rq]')", timeout=60000)
            assert pg.get_attribute("#cut-card .rq-tg", "aria-label") == "Expand the «Bond cuts» panel"
            assert "right-click" in pg.get_attribute("#cut-card .rq-h", "title")
        step("English labels and tooltips", english)
        def substructure():
            wait_for_js(pg, "window.TPDraw?.ready()", timeout=60000)
            pg.evaluate(f"{KJ}.setMolecule('CCO')")
            wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 3")
            pg.evaluate(f"{KJ}.editor.selection(null)")
            open_editor(pg); pg.click("#sub-open")
            pg.wait_for_selector("#sub-run")
            assert "whole drawing (3 atoms)" in pg.inner_text("#sub-query")
            assert not pg.is_visible("#sub-open")
            assert pg.evaluate("document.querySelector('#sub-card').nextElementSibling.id") == "chk-card"
        step("substructure shortcut uses the current drawing and opens one search row", substructure)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
