"""Drop-down toolbar of Disegno (disegno-barra.js): one button for the rings and one for the charge (and the radical mark), menus with the keyboard, mirror of the selected tool, return to Ketcher's own bar."""
# covers: mzlab/web/disegno-barra.js, mzlab/web/disegno-radicale.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8932, wd="/tmp/wd_dbar")
IN = lambda pg, js: pg.evaluate("(() => { const d = document.querySelector('#kframe').contentDocument; return (" + js + ")(d); })()")
def ready(pg):
    pg.click("#nav [data-v=draw]")
    for _ in range(300):
        if pg.evaluate("() => !!(window.TPDraw && TPDraw.ready())"): break
        pg.wait_for_timeout(100)
    pg.wait_for_timeout(800)
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900}); ready(pg)
        def built():
            assert IN(pg, "d => d.documentElement.dataset.tpBar") == "menu"
            assert IN(pg, "d => d.querySelectorAll('#tp-bar button[data-palette][aria-haspopup=menu]').length") == 4
            assert IN(pg, "d => d.querySelectorAll('#tp-bar > .tpb-g > button[aria-haspopup=menu]:not([data-palette])').length") == 3                 # rings, charge, brackets
            assert IN(pg, "d => [...d.querySelectorAll('#tp-bar > .tpb-g > button:not([aria-haspopup])')].map(b => b.dataset.tp).join()") == "variable"   # the variable bond: a plain toggle
            assert IN(pg, "d => d.querySelector('#tp-bar').getAttribute('role')") == "toolbar"
            assert IN(pg, "d => d.querySelector('[class*=BottomToolbar-module_root]').getClientRects().length") == 0, "the native rings column is hidden"
            assert IN(pg, "d => d.querySelector('[data-testid=\"period-table\"]').getClientRects().length") == 1
        step("proxy buttons replace the rings column and the charge buttons (plus the brackets menu), plus the variable bond toggle", built)
        def menu():
            assert IN(pg, "d => d.querySelector('#tp-bar [role=menu]').hidden")
            IN(pg, "d => d.querySelector('#tp-bar [data-tp=rings]').click()")
            assert IN(pg, "d => !d.querySelector('#tp-bar [role=menu]').hidden")
            assert IN(pg, "d => d.querySelectorAll('#tp-bar button:not([data-palette]) + [role=menu] [role=menuitem]').length") == 15, "9 rings + 2 charge items + the radical mark + 3 kinds of brackets exist"
            assert IN(pg, "d => d.querySelector('#tp-bar [data-tp=rings]').getAttribute('aria-expanded')") == "true"
            IN(pg, "d => d.querySelector('#tp-bar [role=menu] [role=menuitem]:nth-child(3)').click()")
            pg.wait_for_timeout(300)
            assert IN(pg, "d => [...d.querySelector('[data-testid=\"template-2\"]').classList].some(c => /selected/i.test(c))"), "the real cyclohexane button is selected"
            assert IN(pg, "d => d.querySelector('#tp-bar [data-tp=rings]').classList.contains('tp-sel')")
            assert IN(pg, "d => d.querySelector('#tp-bar [role=menu]').hidden"), "the menu closes after a choice"
        step("menu opens, choosing an item selects the real Ketcher tool and the proxy mirrors it", menu)
        def selected_colour():
            theme = pg.evaluate("document.documentElement.dataset.theme")
            try:
                for mode in ("dark", "light"):
                    pg.evaluate("mode => document.documentElement.dataset.theme = mode", mode)
                    frames(pg, 4)
                    assert IN(pg, """d => {
                        const proxy = d.querySelector('#tp-bar [data-tp=rings]');
                        const real = d.querySelector('[data-testid="template-2"]');
                        return proxy.getAttribute('aria-pressed') === 'true' &&
                            getComputedStyle(proxy.querySelector('svg')).color === getComputedStyle(real).color;
                    }"""), mode
            finally:
                pg.evaluate("t => {if (t == null) delete document.documentElement.dataset.theme; else document.documentElement.dataset.theme = t}", theme)
        step("selected ring icon follows the editor's active tool colour in both themes", selected_colour)
        def one_click():
            fr = pg.frame_locator("#kframe"); sel = lambda tid: IN(pg, "d => [...d.querySelector('[data-testid=\"" + tid + "\"]').classList].some(c => /selected/i.test(c))")
            for grp, tid, nxt in (("charge", "charge-plus", "charge-minus"), ("rings", "template-2", "template-1")):
                fr.locator(f"#tp-bar [data-tp={grp}]").click()
                assert IN(pg, f"d => d.querySelector('#tp-bar [data-tp={grp}]').getAttribute('aria-expanded')") == "true", grp
                wait_for_js(pg, f"(()=>{{const d=document.querySelector('#kframe').contentDocument;return [...d.querySelector('[data-testid=\"{tid}\"]').classList].some(c=>/selected/i.test(c))}})()")
                fr.locator(f"#tp-bar [data-tp={grp}]").click()
                assert IN(pg, f"d => d.querySelector('#tp-bar [data-tp={grp}]').getAttribute('aria-expanded')") == "false", "a second click closes"
                assert sel(tid), "and keeps the tool"
        step("one click on a group opens its menu AND selects its current tool; a second click closes it", one_click)
        def keys():
            fr = pg.frame_locator("#kframe")
            IN(pg, "d => d.querySelector('#tp-bar [data-tp=charge]').focus()")
            fr.locator("#tp-bar [data-tp=charge]").press("ArrowDown")
            assert IN(pg, "d => d.activeElement.getAttribute('role')") == "menuitem"
            fr.locator("#tp-bar [data-tp=charge] ~ [role=menu] [role=menuitem]").first.press("ArrowDown")
            assert IN(pg, "d => d.activeElement.getAttribute('aria-label')") in ("Charge −", "Carica −")
            pg.keyboard.press("Escape")
            assert IN(pg, "d => d.activeElement.dataset.tp") == "charge", "Esc closes and gives the focus back"
            assert IN(pg, "d => d.querySelector('#tp-bar [data-tp=charge] ~ [role=menu]').hidden")
        step("keyboard: ArrowDown opens, arrows move, Esc closes", keys)
        def native_focus():
            fr = pg.frame_locator("#kframe")
            charge = fr.locator("#tp-bar [data-tp=charge]")
            charge.press("ArrowDown")
            assert charge.get_attribute("aria-expanded") == "true"
            save = fr.locator('[data-testid="save-file-button"]')
            save.focus()
            assert save.evaluate("el => el === el.ownerDocument.activeElement")
            assert charge.get_attribute("aria-expanded") == "false"
            assert fr.locator("#tp-bar [data-tp=charge] ~ [role=menu]").is_hidden()
        step("focus moving to a native editor button dismisses the tool menu", native_focus)
        def sizes():
            r0 = IN(pg, "d => { const b = d.querySelector('#tp-bar [data-tp=rings]').getBoundingClientRect(); return [b.width, b.height]; }")
            assert min(r0) >= 27, r0
        step("button size on a desktop", sizes)
        def tools():
            pg.click("#draw-editor")
            pg.click("#tools-card summary"); pg.uncheck("input[data-t=rings]"); pg.wait_for_timeout(300)
            assert IN(pg, "d => d.querySelector('#tp-bar [data-tp=rings]').getClientRects().length") == 0
            assert IN(pg, "d => d.querySelector('#tp-bar [data-tp=charge]').getClientRects().length") == 1
            pg.click("#tools-def"); pg.wait_for_timeout(300)
            assert IN(pg, "d => d.querySelector('#tp-bar [data-tp=rings]').getClientRects().length") == 1
        step("the rings tool choice hides and shows the rings button", tools)
        def back():
            IN(pg, "d => d.querySelector('#tp-bar').remove()")
            pg.wait_for_timeout(300)
            assert IN(pg, "d => d.documentElement.dataset.tpBar") == "native"
            assert IN(pg, "d => d.querySelector('[class*=BottomToolbar-module_root]').getClientRects().length") == 1, "Ketcher's own rings column is back"
        step("if the bar disappears, Ketcher's own toolbar comes back", back)
        ctx = r.b.new_context(viewport={"width": 1366, "height": 1024}, has_touch=True, is_mobile=True) if hasattr(r, "b") and r.b else None
        if ctx:
            tp = ctx.new_page(); tp.goto(f"http://127.0.0.1:{r.port}/"); tp.wait_for_timeout(2500); ready(tp)
            def touch():
                b = IN(tp, "d => { const b = d.querySelector('#tp-bar [data-tp=rings]').getBoundingClientRect(); return [b.width, b.height]; }")
                assert min(b) >= 39.5, ("40 px on touch (WCAG 2.5.8)", b)
            step("touch: buttons of 40 px", touch)
        pg.screenshot(path=SH + "k_barra.png")
finally:
    r.close()
r.report()
for s_ in steps: print(' ', s_)
sys.exit(1 if [x for x in steps if x[1] != 'ok'] else 0)
