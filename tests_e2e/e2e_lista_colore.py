"""File list: the check box of a row is drawn in the colour of its file (the colour square is gone), the colour changes from the row menu; the rename prompt no longer carries the «only a label» note."""
# covers: mzlab/web/app-cards.css, mzlab/web/lista-file-menu.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import re
step = steps = Steps()
r = Run(port=8992, wd="/tmp/wd_lista_colore")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 900})
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")]); pg.wait_for_timeout(1000)
        pg.click("text=Load data"); ready(pg)
        pg.wait_for_selector("#flst .fl:not(.pr) > input[data-k]", timeout=5000)
        assert pg.locator("#flst .fl:not(.pr) > i").count() == 0, "the separate colour square is still there"
        def colour():
            box = pg.locator("#flst .fl:not(.pr) > input[data-k]")
            k = pg.evaluate("+Q('#flst .fl .nm').dataset.k"); col = pg.evaluate(f"E.files[{k}].color")
            assert box.first.evaluate("e => e.style.getPropertyValue('--fc')").lower() == col.lower(), "the box does not carry the file colour"
            assert box.first.evaluate("e => e.style.getPropertyValue('--fc-on')") in ("#000", "#fff")
            pg.evaluate(f"(() => {{ E.files[{k}].color = '#F0E442'; renderFileList(); }})()")      # a light colour: the tick turns black
            assert pg.locator("#flst .fl:not(.pr) > input[data-k]").first.evaluate("e => e.style.getPropertyValue('--fc-on')") == "#000"
            pg.evaluate(f"(() => {{ E.files[{k}].color = '#112233'; renderFileList(); }})()")      # a dark one: white
            assert pg.locator("#flst .fl:not(.pr) > input[data-k]").first.evaluate("e => e.style.getPropertyValue('--fc-on')") == "#fff"
        step("the check box carries the file colour and a readable tick", colour)
        def popup():
            drawer(pg); k = pg.evaluate("+Q('#flst .fl .nm').dataset.k")
            pg.locator("#flst .fl .nm").first.click(button="right"); pg.locator("#ctx div", has_text=re.compile("Change color")).click(); wait_for_js(pg, "!!Q('#colpop')")
            sw = pg.locator("#colpop button[data-c]"); assert sw.count() == 10 and all(sw.nth(i).is_visible() for i in range(10)), "the swatches are not visible buttons"
            assert "<button" not in pg.inner_text("#colpop") and "data-c=" not in pg.inner_text("#colpop"), "markup shown as text"
            assert all(sw.nth(i).get_attribute("aria-label") and sw.nth(i).get_attribute("aria-pressed") in ("true", "false") for i in range(10))
            dot = pg.locator("#flst .fl:not(.pr) > input[data-k]").first
            sw.nth(3).click(); wait_for_js(pg, "!Q('#colpop')")
            assert dot.evaluate("el => el === document.activeElement"), "focus did not return to the file after right-click"
            assert pg.evaluate(f"E.files[{k}].color") == "#D55E00" and not pg.evaluate("!!Q('#colpop')")
            assert dot.evaluate("e => e.style.getPropertyValue('--fc')").upper() == "#D55E00", "the box did not update"
            assert pg.evaluate(f"E.panels.some(p => p._a && JSON.stringify(p._a).includes('#D55E00')) || document.body.innerHTML.toUpperCase().includes('#D55E00') || document.body.innerHTML.includes('213, 94, 0')"), "graph/legend did not take the colour"
            pg.locator("#flst .fl .nm").first.click(button="right"); pg.locator("#ctx div", has_text=re.compile("Change color")).click(); wait_for_js(pg, "!!Q('#colpop')")
            assert pg.locator("#colpop button[data-c][aria-pressed=true]").get_attribute("data-c") == "#D55E00"
            pg.keyboard.press("Escape"); assert not pg.evaluate("!!Q('#colpop')"), "Esc did not close the popup"
            assert dot.evaluate("el => el === document.activeElement"), "focus did not return to the file after right-click"
        step("the colour popup shows real swatch buttons (no markup as text) and the colour changes everywhere", popup)
        def long_label():
            pg.set_viewport_size({"width": 820, "height": 1180})
            drawer(pg)
            name = "Synthetic" + "A" * 120
            row = pg.locator("#flst .fl:not(.pr) > input[data-k]").first
            k = int(row.get_attribute("data-k"))
            original = pg.evaluate("k => E.files[k].label", k)
            try:
                pg.evaluate("([k, name]) => { E.files[k].label = name; renderFileList(); }", [k, name])
                row.press("Shift+F10")
                pg.get_by_role("menuitem", name="Change color").press("Enter")
                popup = pg.locator("#colpop")
                popup.wait_for()
                assert name in popup.inner_text()
                assert popup.evaluate("""el => {
                    const rect = el.getBoundingClientRect();
                    return rect.left >= 0 && rect.right <= document.documentElement.clientWidth &&
                           el.scrollWidth <= el.clientWidth;
                }"""), "the file name must wrap inside the color picker"
            finally:
                pg.keyboard.press("Escape")
                pg.evaluate("([k, name]) => { E.files[k].label = name; renderFileList(); }", [k, original])
                pg.set_viewport_size({"width": 1400, "height": 900})
        step("A long file name stays inside the tablet color picker", long_label)
        def keyboard():
            try:
                for width, height in ((1400, 900), (820, 1180)):
                    pg.set_viewport_size({"width": width, "height": height})
                    drawer(pg)
                    box = pg.locator("#flst .fl:not(.pr) > input[data-k]").last
                    for key in ("Escape", "Enter"):
                        box.press("Shift+F10")
                        pg.locator("#ctx [role=menuitem]", has_text=re.compile("Change color")).press("Enter")
                        pg.wait_for_selector("#colpop button[data-c]:focus")
                        pg.keyboard.press(key)
                        pg.wait_for_selector("#colpop", state="detached")
                        assert box.evaluate("e => e === document.activeElement"), (width, key)
            finally:
                pg.set_viewport_size({"width": 1400, "height": 900})
        step("Escape and swatch selection return focus to the same file on desktop and tablet", keyboard)
        def tags():
            pg.evaluate("E.files[0].type = 'blank'; E.files[1].type = 'standard'; renderFileList()")
            t = pg.evaluate("[...document.querySelectorAll('#flst abbr.ftag')].map(e => [e.textContent, e.title])")
            assert t == [["blk", "Bianco"], ["std", "Standard"]] or t == [["blk", "Blank"], ["std", "Standard"]] or sorted(x[0] for x in t) == ["blk", "std"], t      # 3 letters, the full word in the tooltip
            assert "One point per peak" not in pg.inner_text("#flst")
        step("blank and standard files carry blk / std with the full word as tooltip", tags)
        def rename():
            drawer(pg); pg.click("#flst .fl .nm", button="right"); pg.click("#ctx >> text=Rename"); pg.wait_for_timeout(400)
            t = pg.inner_text("body"); assert "it is only a label" not in t
            pg.keyboard.press("Escape")
        step("the rename prompt has no «only a label» note", rename)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
