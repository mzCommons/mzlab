# e2e_barra_fit: the toolbar fits across desktop, tablet and phone widths (nothing overflows, the labels step down as the room shrinks), fit() forces few layouts, and Ctrl+B still toggles the drawer
# covers: mzlab/web/barra.js, mzlab/web/toolbar-groups.js, mzlab/web/app-header.css, mzlab/web/app-files-panel.css
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
WIDTHS = (320, 480, 500, 768, 820, 834, 1024, 1180, 1280, 1366, 1440, 1920)
r = Run(port=8842, wd="/tmp/wd_barrafit")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz(f"B_FullMass-t{t}") for t in (0, 10, 15)])
        frames(pg, 3); pg.click("text=Load data"); ready(pg)
        cdp = pg.context.new_cdp_session(pg); cdp.send("Performance.enable")
        layouts = lambda: next(m["value"] for m in cdp.send("Performance.getMetrics")["metrics"] if m["name"] == "LayoutCount")
        res = {}
        def fits():
            for w in WIDTHS:
                pg.set_viewport_size({"width": w, "height": 900}); frames(pg, 3); pg.evaluate("BARRA.fit()")
                a = layouts(); pg.evaluate("BARRA.fit()"); n = layouts() - a
                over = pg.evaluate("(()=>{const b=document.querySelector('#stbar');return b.scrollWidth-b.clientWidth})()")
                res[w] = (pg.evaluate("BARRA.labelLevel"), n)
                assert over <= 0, (w, "overflow", over)
                assert n <= 12, (w, "layouts", n)
        step("desktop, tablet and phone widths: no overflow, bounded layouts", fits)
        def steps_down():
            order = ["all", "main", "none"]
            lv = [order.index(res[w][0]) for w in WIDTHS]
            assert lv == sorted(lv, reverse=True), res          # wider bar never has less text than a narrower one
        step("label level never grows as the bar narrows", steps_down)
        def keyboard():
            # Compare the keyboard path with the visual order, including after a command leaves the bar and returns.
            gear = pg.locator("#np-set")
            stops = pg.locator('#stbar button[tabindex="0"]:visible')
            for w, h, cap in ((1440, 900, 0), (500, 800, 0), (820, 1180, 0), (820, 1180, 200), (1180, 820, 0), (1280, 900, 0)):      # cap: a tablet bar one step tighter, whatever the fonts
                pg.set_viewport_size({"width": w, "height": h}); frames(pg, 3)
                # Exercise a constrained bar even if the browser frees a whole row at 500 px.
                pg.evaluate("([w, cap]) => { Q('#stbar').style.maxWidth = cap ? cap + 'px' : w === 500 ? '156px' : ''; BARRA.fit(); }", [w, cap])
                # the Scan menu of a scanned file is a split button (data-cmd-main/-car, covered by e2e_barra_split): the order below is of the plain buttons, the arrow keys also visit its two parts
                ids = pg.locator("#stbar button[data-cmd]:visible").evaluate_all("""bs => bs
                    .sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left)
                    .map(b => b.dataset.cmd)""")
                wide = ["file", "libraries", "addloss", "ptable", "search"]
                compact = ["file", "libraries", "chemistry", "search"]
                assert ids[:2] == ["file", "libraries"] and ids[-1] == "search", (w, ids)
                # the third step of toolbar-groups.js: Scan goes to «More» while the chemistry menu is still whole (1 px of a font decides at 820 px)
                assert ids[2:-1] in (wide[2:-1], ["addloss", "ptable"], ["chemistry"], ["chemistry", "more"], ["more"]), (w, ids)
                dropped = pg.evaluate("Q('#stbar').dataset.dropped").split(",")
                if ids[2:-1] == ["chemistry", "more"]: assert dropped == ["addloss", "ptable", "scan"], (w, ids, dropped)
                if w >= 1180: assert ids == wide, (w, ids)
                if cap: assert ids[2:-1] == ["chemistry", "more"], (w, cap, ids)
                if w == 500: assert ids in (compact, ["file", "libraries", "more", "search"]), (w, ids)      # a scanned file adds the Scan menu: it folds into «More» with the rest
                assert gear.locator("svg").is_visible() and not gear.inner_text().strip() and gear.get_attribute("aria-label") == "Settings", w
                pg.keyboard.press("Alt+0")
                walk = pg.locator("#stbar button:visible").evaluate_all("""bs => bs
                    .sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left)
                    .map(b => b.dataset.cmd || b.dataset.cmdMain || b.dataset.cmdCar)""")
                for i, cmd in enumerate(walk):
                    pg.keyboard.press("ArrowRight" if i else "Home")
                    focused = stops.evaluate_all("bs => bs.map(b => b === document.activeElement && (b.dataset.cmd || b.dataset.cmdMain || b.dataset.cmdCar))")
                    assert focused == [cmd], (w, cmd, focused)
                    if cmd == "libraries":
                        assert pg.get_attribute("#stbar [data-cmd=libraries]", "aria-haspopup") is None
                        pg.keyboard.press("Enter"); pg.wait_for_selector("#libdlg[open]")
                        assert not pg.is_visible("#stmenu") and pg.locator("#libdlg [role=tab]").count() == 3
                        pg.keyboard.press("Escape"); pg.wait_for_selector("#libdlg", state="hidden")
                        stops.first.focus()
                    if cmd == "chemistry":
                        pg.keyboard.press("Enter")
                        items = pg.locator("#stmenu [role^=menuitem]")
                        expected = ["addloss", "ptable"]
                        assert items.evaluate_all("bs => bs.map(b => b.dataset.cmd)") == expected, (w, cmd)
                        pg.keyboard.press("Home")
                        pg.keyboard.press("ArrowDown")
                        assert items.nth(1).evaluate("b => b === document.activeElement")
                        pg.keyboard.press("Escape")
                        assert not pg.is_visible("#stmenu")
                        assert stops.evaluate("b => b === document.activeElement && b.getAttribute('aria-expanded') === 'false'")
                if w == 500:
                    pg.keyboard.press("Enter"); pg.wait_for_selector("#pal-in:focus")
                    pg.keyboard.press("Escape"); pg.wait_for_selector("#tb-search:focus")
                    pg.keyboard.press("Enter"); pg.wait_for_selector("#pal-in:focus")
                    for _ in range(3): pg.keyboard.press("ArrowUp")      # wraps past the two scan commands that a scanned file adds at the end of the list
                    assert pg.inner_text('#pal-l [aria-selected=true] .pal-t') == "Periodic table"
                    pg.keyboard.press("Enter")
                    pg.wait_for_selector("#refdlg[open]")
                    pg.keyboard.press("Escape")
        step("fixed visual and keyboard order, icon-only settings, Search restores focus and opens a dropped tool", keyboard)
        def resize_menu():
            scan = pg.locator('#stbar [data-cmd-car="scan"]')
            pg.set_viewport_size({"width": 1440, "height": 900}); frames(pg, 4)
            scan.press("Enter"); pg.keyboard.press("ArrowDown")
            menu = pg.locator("#stmenu")
            rows = menu.locator("button")
            assert rows.evaluate_all("bs => bs.every(b => b.offsetHeight >= 28)")
            try:
                cdp.send("Emulation.setTouchEmulationEnabled", {"enabled": True})
                frames(pg, 3)
                assert pg.evaluate("matchMedia('(pointer:coarse)').matches")
                assert rows.evaluate_all("bs => bs.length > 0 && bs.every(b => b.offsetHeight >= 44)")
            finally:
                cdp.send("Emulation.setTouchEmulationEnabled", {"enabled": False})
            pg.set_viewport_size({"width": 1024, "height": 768}); frames(pg, 4)
            assert menu.locator('[data-cmd="lst"]:focus').count() == 1
            assert menu.evaluate("""m => {
                const r = m.getBoundingClientRect(), a = document.querySelector('#stbar [data-cmd-car="scan"]').getBoundingClientRect();
                return r.left >= 0 && r.right <= innerWidth && r.left < a.right && r.right > a.left;
            }""")
            pg.set_viewport_size({"width": 390, "height": 844}); frames(pg, 4)
            pg.evaluate("Q('#stbar').style.maxWidth = '156px'; BARRA.fit()")
            assert scan.is_hidden() and scan.get_attribute("aria-expanded") == "false"
            assert not menu.count() and pg.locator('#stbar [data-cmd="more"]:focus').count() == 1
            pg.keyboard.press("Enter")
            assert menu.locator('[data-cmd="lst"]').is_visible()
            pg.keyboard.press("Escape")
            pg.evaluate("Q('#stbar').style.maxWidth = ''; BARRA.fit()")
        step("Scan follows its trigger after resize and returns focus to More when folded", resize_menu)
        def ctrlb():
            pg.set_viewport_size({"width": 1440, "height": 900}); frames(pg, 3)
            before = pg.evaluate("BARRA.isOpen()")
            pg.keyboard.press("Control+b"); frames(pg, 3)
            assert pg.evaluate("BARRA.isOpen()") != before, "Ctrl+B did not toggle the drawer"
        step("Ctrl+B toggles the drawer (merged keydown handler)", ctrlb)
        def unfold_add():
            pg.evaluate("BARRA.close(false)")
            pg.set_viewport_size({"width": 500, "height": 900})
            pg.wait_for_selector("#np-add-panel", state="visible")
            pg.locator("#np-add-panel").press("Enter")
            pg.wait_for_selector("#stmenu")
            pg.keyboard.press("Home")
            pg.keyboard.press("ArrowDown")
            assert pg.is_visible('#stmenu [data-cmd="spec"]:focus')
            count = pg.evaluate("E.panels.length")
            pg.set_viewport_size({"width": 1440, "height": 900})
            pg.wait_for_selector("#np-spec", state="visible")
            assert not pg.is_visible("#stmenu")
            assert pg.is_visible("#np-spec:focus")
            assert pg.evaluate("E.panels.length") == count
        step("Unfolding Add preserves the focused command without activating it", unfold_add)

        def add_strip():
            def check(w, panel):
                pg.set_viewport_size({"width": w, "height": 900})
                pg.evaluate("BARRA.show('file',{noFocus:true})" if panel else "BARRA.close(false)")
                if panel: pg.evaluate("width => BARRA.setWidth(width)", panel)
                frames(pg, 5)
                geometry = pg.evaluate("""() => {
                    const add = document.querySelector('#g-add'), rect = add.getBoundingClientRect();
                    const tools = document.querySelector('#tools');
                    const buttons = [...add.querySelectorAll('button')].filter(b => b.offsetParent);
                    return {ids: buttons.map(b => b.id), overflow: tools.scrollWidth - tools.clientWidth,
                        clipped: buttons.filter(b => {const r = b.getBoundingClientRect();
                            return r.left < rect.left - 1 || r.right > rect.right + 1 ||
                                   b.scrollWidth > b.clientWidth + 1;}).map(b => b.id)};
                }""")
                assert not geometry["clipped"] and geometry["overflow"] <= 1, (w, panel, geometry)
                assert pg.is_visible("#tools #np-method")
                return geometry["ids"]
            direct = ["np-chrom", "np-spec", "np-map", "np-mrm"]
            assert check(1440, 0) == direct
            for w, panel in ((1180, 280), (1180, 460), (834, 0), (820, 0), (1024, 280)):
                assert check(w, panel) in (direct, ["np-add-panel"]), (w, panel)
            pg.evaluate("""() => {
                document.documentElement.style.setProperty('--tz', '1.46');
                for (const el of document.querySelectorAll('#g-add button:not(#np-add-panel) span, #stbar .tl'))
                    el.textContent += ' with an extended translation';
            }""")
            assert check(1024, 470) in (direct, ["np-add-panel"])
            # Even four icons cannot fit in this narrow workspace.
            assert check(500, 0) == ["np-add-panel"]
            assert pg.evaluate("Q('#stbar').scrollWidth <= Q('#stbar').clientWidth")
            count = pg.evaluate("BARRA.fitStats.n")
            frames(pg, 8)
            assert pg.evaluate("BARRA.fitStats.n") - count <= 1, "continuous refit at steady width"
            trigger = pg.locator("#g-add.deck #np-add-panel")
            trigger.press("Enter"); pg.wait_for_selector("#stmenu")
            rows = pg.locator("#stmenu [role^=menuitem]")
            assert rows.evaluate_all("bs => bs.map(b => b.dataset.cmd)") == ["chrom", "spec", "map", "mrm"]
            assert rows.last.get_attribute("aria-disabled") == "true"
            pg.keyboard.press("Home"); pg.keyboard.press("ArrowDown")
            assert rows.nth(1).evaluate("b => document.activeElement === b")
            assert rows.nth(1).evaluate("""b => {
                const s = getComputedStyle(b);
                return b.matches(":focus-visible") && s.outlineStyle === "solid"
                    && parseFloat(s.outlineWidth) > 0 && parseFloat(s.outlineOffset) < 0;
            }""")
            pg.keyboard.press("Escape"); pg.wait_for_selector("#np-add-panel:focus")
            assert not pg.is_visible("#stmenu") and trigger.get_attribute("aria-expanded") == "false"
            before = pg.locator(".pnl.spec").count()
            trigger.press("Enter"); pg.keyboard.press("Home"); pg.keyboard.press("ArrowDown"); pg.keyboard.press("Enter")
            wait_for_js(pg, f"document.querySelectorAll('.pnl.spec').length === {before + 1}")
            pg.click("#np-undo")
            wait_for_js(pg, f"document.querySelectorAll('.pnl.spec').length === {before}")
        step("Add stays whole as the sidebar resizes, supports enlarged text, keyboard, Escape and Undo", add_strip)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(result != "ok" for _, result in steps) else 0)
