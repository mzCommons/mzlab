"""Disegno: extra Ctrl+Z with the focus outside the canvas raises no error box; the canvas menu is a keyboard menu and closes on a click or Esc inside the Ketcher frame."""
# covers: mzlab/web/disegno-menu.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8993, wd="/tmp/wd_disegno_menu")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.click("#nav [data-v=draw]")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        KJ = "document.querySelector('#kframe').contentWindow.ketcher"
        pg.evaluate(f"{KJ}.addFragment('CCO')"); wait_for_js(pg, f"!{KJ}.editor.struct().isBlank()")
        def undo():
            pg.evaluate("document.activeElement && document.activeElement.blur()")
            if pg.locator("#errbox").count(): pg.evaluate("document.getElementById('errbox').remove()")       # an earlier error (e.g. a wasm not built) must not hide this check
            for _ in range(3): pg.keyboard.press("Control+z")
            pg.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))"); assert pg.locator("#errbox").count() == 0, "error box: " + (pg.locator("#errbox").inner_text() if pg.locator("#errbox").count() else "")
        step("3x Ctrl+Z with the focus outside the canvas raise no error box", undo)
        pg.evaluate(f"{KJ}.addFragment('CCO')"); wait_for_js(pg, f"!{KJ}.editor.struct().isBlank()")
        OPEN = """(()=>{const d=document.querySelector('#kframe').contentDocument;d.body.dispatchEvent(new d.defaultView.MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:200,clientY:200}))})()"""
        def opened():
            for _ in range(20):                                          # one right click at a time: a newer one replaces the menu of an older one still filling
                pg.evaluate(OPEN)
                try: pg.wait_for_selector("#ctx:not([hidden]) div[role=menuitem]", timeout=3000); return
                except Exception: pass
            raise AssertionError("menu did not open")
        step("the menu opens with role=menu and menuitem rows", lambda: (opened(), pg.wait_for_selector("#ctx[role=menu]")))
        def click_closes():
            pg.evaluate("(()=>{const d=document.querySelector('#kframe').contentDocument;d.body.dispatchEvent(new d.defaultView.MouseEvent('mousedown',{bubbles:true}))})()")
            assert pg.locator("#ctx").is_hidden()
        step("a click inside the Ketcher frame closes it", click_closes)
        def esc_closes():
            opened()
            pg.evaluate("(()=>{const d=document.querySelector('#kframe').contentDocument;d.body.dispatchEvent(new d.defaultView.KeyboardEvent('keydown',{key:'Escape',bubbles:true}))})()")
            assert pg.locator("#ctx").is_hidden()
        step("Esc inside the Ketcher frame closes it", esc_closes)
        def keys():
            opened()
            # ArrowDown stays at the same level. Copy has its own nested, initially hidden menu items.
            rows = pg.locator("#ctx > div[role=menuitem]")
            rows.first.focus(); pg.keyboard.press("ArrowDown")
            assert rows.nth(1).is_visible() and rows.nth(1).evaluate("e => document.activeElement === e"), "arrow did not move"
            pg.keyboard.press("Escape"); assert pg.locator("#ctx").is_hidden()
        step("arrows move between items and Esc closes", keys)
        def more_button():
            fr = pg.frame_locator("#kframe"); b = fr.locator('#tp-bar button[data-tp=more]')
            b.wait_for(timeout=10000); assert b.get_attribute("aria-label"), "no label"
            for _ in range(10):                                          # the first click can land while the menu of the structure is still filling
                b.click()
                try: pg.wait_for_selector("#ctx:not([hidden]) div[role=menuitem]", timeout=3000); break
                except Exception: pass
            else: raise AssertionError("the more-actions button did not open the menu")
            pg.keyboard.press("Escape")
        step("a visible more-actions button opens the same menu", more_button)
        def more_keyboard():
            fr = pg.frame_locator("#kframe"); b = fr.locator('#tp-bar button[data-tp=more]')
            for _ in range(10):                                          # Enter on the focused button: the menu takes the focus
                b.focus(); pg.keyboard.press("Enter")
                try: pg.wait_for_selector("#ctx:not([hidden]) div[role=menuitem]", timeout=3000); break
                except Exception: pass
            else: raise AssertionError("Enter on the more-actions button did not open the menu")
            wait_for_js(pg, "document.activeElement && document.activeElement.closest('#ctx') !== null")
            pg.keyboard.press("Escape"); assert pg.locator("#ctx").is_hidden()
            assert pg.evaluate("document.querySelector('#kframe').contentDocument.activeElement.dataset.tp") == "more", "Esc did not give the focus back to the button"
        step("more-actions from the keyboard: focus in the menu, Esc back to the button", more_keyboard)
        def short_menu():
            pg.set_viewport_size({"width": 640, "height": 300})  # 1280 by 600 at 200% zoom
            try:
                # Start from one searchable structure, independent of the preceding undo and paste history.
                pg.evaluate(f"{KJ}.setMolecule('CCO')")
                wait_for_js(pg, f"{KJ}.editor.struct().atoms.size === 3")
                pg.evaluate(f"{KJ}.editor.selection('all')")
                wait_for_js(pg, f"{KJ}.editor.selection()?.atoms?.length === 3")
                more = pg.frame_locator("#kframe").locator('#tp-bar button[data-tp=more]')
                more.press("Enter")
                menu = pg.locator("#ctx")
                menu.wait_for(state="visible")
                assert menu.locator(':scope > [data-row="link-search"]').is_visible(), menu.inner_text()
                pg.keyboard.press("End")
                assert menu.evaluate("m => m.lastElementChild === document.activeElement && document.activeElement.getBoundingClientRect().bottom <= innerHeight")
                for action in ("copy-values", "link-search"):
                    row = menu.locator(f':scope > [data-row="{action}"]')
                    row.press("ArrowRight")
                    pg.keyboard.press("End")
                    assert menu.evaluate("""m => {
                        const item = document.activeElement, r = item.getBoundingClientRect();
                        return !!item.closest('.ctx-sub') && r.top >= 0 && r.bottom <= innerHeight;
                    }""")
                    pg.keyboard.press("Escape")
                    assert row.evaluate("e => document.activeElement === e")
                pg.keyboard.press("Escape")
                assert menu.is_hidden()
                assert more.evaluate("e => e.ownerDocument.activeElement === e")
            finally:
                pg.set_viewport_size({"width": 1440, "height": 900})
        step("zoomed selection menu keeps the last action and both submenus reachable", short_menu)
        def edges():
            pg.evaluate(f"{KJ}.addFragment('c1ccccc1')"); pg.evaluate(f"{KJ}.addFragment('CCN')")
            bad_all = []
            for vw, vh in ((1024, 600), (820, 1180), (1180, 820)):      # desktop and tablet in both orientations
                pg.set_viewport_size({"width": vw, "height": vh}); pg.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))")
                for corner in ("br", "bl", "tr"):
                    pg.evaluate("""([c]) => { const f = document.querySelector('#kframe'), d = f.contentDocument, w = f.getBoundingClientRect();
                        const x = c[1] === 'r' ? Math.min(w.width, innerWidth - w.left) - 4 : 4, y = c[0] === 'b' ? Math.min(w.height, innerHeight - w.top) - 4 : 4;
                        d.body.dispatchEvent(new d.defaultView.MouseEvent('contextmenu', {bubbles: true, cancelable: true, clientX: x, clientY: y})) }""", [corner])
                    pg.wait_for_selector("#ctx:not([hidden]) div[role=menuitem]", timeout=5000)
                    pg.evaluate("document.querySelectorAll('#ctx [aria-haspopup=menu]').forEach(e => e.click())")
                    bad = pg.evaluate("""(() => { const vw = document.documentElement.clientWidth, vh = innerHeight, out = [];
                        for (const e of [document.querySelector('#ctx'), ...document.querySelectorAll('#ctx .ctx-sub:not([hidden])')]) { const r = e.getBoundingClientRect();
                            if (r.width && (r.left < -0.5 || r.top < -0.5 || r.right > vw + 0.5 || r.bottom > vh + 0.5)) out.push([e.className || e.id, Math.round(r.left), Math.round(r.top), Math.round(r.right), Math.round(r.bottom)]) }
                        return out })()""")
                    if bad: bad_all.append((vw, vh, corner, bad))
                    pg.evaluate("document.querySelector('#ctx').hidden = true")
            pg.set_viewport_size({"width": 1440, "height": 900})
            assert not bad_all, bad_all
        step("the menu and its submenus stay inside the window at the edges, several molecules, desktop and tablet", edges)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
